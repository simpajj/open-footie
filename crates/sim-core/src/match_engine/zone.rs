//! Discrete pitch geometry.
//!
//! The pitch is a 5 × 3 grid: five length bands from one goal line to the other
//! and three width lanes. A `Zone` is always expressed from the home team's
//! point of view, which makes event streams and replays unambiguous. The engine
//! flips it into team-relative coordinates when it selects actors.
//!
//! ```text
//! length 4  ┌──────┬──────┬──────┐  away goal
//!           │      │      │      │
//! length 3  ├──────┼──────┼──────┤
//!           │      │      │      │
//! length 2  ├──────┼──────┼──────┤  halfway
//!           │      │      │      │
//! length 1  ├──────┼──────┼──────┤
//!           │      │      │      │
//! length 0  └──────┴──────┴──────┘  home goal
//!             lane 0  lane 1  lane 2
//! ```

use serde::{Deserialize, Serialize};

/// Number of length bands on the pitch.
pub const LENGTH_ZONES: u8 = 5;
/// Number of width lanes on the pitch.
pub const WIDTH_LANES: u8 = 3;

/// A discrete cell on the pitch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Zone {
    /// `0` is the home team's own goal line, `4` is the away goal line.
    pub length: u8,
    /// `0` is the home team's left touchline, `2` is its right touchline.
    pub lane: u8,
}

impl Zone {
    /// Centre of the pitch, used for kick-offs.
    pub const KICKOFF: Self = Self { length: 2, lane: 1 };

    /// Validate and construct a zone.
    pub const fn new(length: u8, lane: u8) -> Option<Self> {
        if length < LENGTH_ZONES && lane < WIDTH_LANES {
            Some(Self { length, lane })
        } else {
            None
        }
    }

    pub const fn is_valid(self) -> bool {
        self.length < LENGTH_ZONES && self.lane < WIDTH_LANES
    }

    /// The same cell as seen from the away team's perspective. Length flips,
    /// lane mirrors.
    pub const fn flipped(self) -> Self {
        Self {
            length: LENGTH_ZONES - 1 - self.length,
            lane: WIDTH_LANES - 1 - self.lane,
        }
    }

    /// Clamp a desired length/lane pair into the grid.
    pub const fn clamped(length: i16, lane: i16) -> Self {
        let length = if length < 0 {
            0
        } else if length >= LENGTH_ZONES as i16 {
            LENGTH_ZONES - 1
        } else {
            length as u8
        };
        let lane = if lane < 0 {
            0
        } else if lane >= WIDTH_LANES as i16 {
            WIDTH_LANES - 1
        } else {
            lane as u8
        };
        Self { length, lane }
    }
}

impl Default for Zone {
    fn default() -> Self {
        Self::KICKOFF
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zone_geometry_is_bounded() {
        assert!(Zone::new(4, 2).is_some());
        assert!(Zone::new(5, 1).is_none());
        assert!(Zone::new(1, 3).is_none());
        assert_eq!(Zone::clamped(-3, 9), Zone { length: 0, lane: 2 });
        assert_eq!(Zone::clamped(9, -3), Zone { length: 4, lane: 0 });
    }

    #[test]
    fn away_flip_is_its_own_inverse() {
        let zone = Zone::new(3, 2).expect("valid");
        assert_eq!(zone.flipped().flipped(), zone);
        assert_eq!(zone.flipped(), Zone { length: 1, lane: 0 });
    }
}
