// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use crate::{FLOORS, GROUND_FLOOR, Position};

/// The part of the map the server keeps the client informed about: some tiles around the player, on every floor that
/// can be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub center: Position,
}

impl View {
    /// The first column and line, counted from the player.
    pub const LEFT: i32 = -8;
    pub const TOP: i32 = -6;
    pub const COLUMNS: i32 = 18;
    pub const LINES: i32 = 14;
    /// The most floors there can be.
    pub const FLOORS: usize = GROUND_FLOOR as usize + 1;
    /// Floors seen above and below the one of who is underground.
    const REACH: u8 = 2;

    /// The highest and the lowest one.
    pub const fn floors(self) -> (u8, u8) {
        let z = self.center.z;
        if z <= GROUND_FLOOR {
            return (0, GROUND_FLOOR);
        }
        let lowest = z.saturating_add(Self::REACH);
        (z - Self::REACH, if lowest < FLOORS { lowest } else { FLOORS - 1 })
    }

    /// Floors are drawn one tile to the side for each level of distance, and what is seen of them moves as much.
    pub fn shift(self, floor: u8) -> i32 {
        i32::from(self.center.z) - i32::from(floor)
    }

    pub fn contains(self, at: Position) -> bool {
        let (highest, lowest) = self.floors();
        let shift = self.shift(at.z);
        let column = i32::from(at.x) - i32::from(self.center.x) - shift - Self::LEFT;
        let line = i32::from(at.y) - i32::from(self.center.y) - shift - Self::TOP;
        (highest..=lowest).contains(&at.z) && (0..Self::COLUMNS).contains(&column) && (0..Self::LINES).contains(&line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floors_move_to_the_side_with_the_distance() {
        let view = View { center: Position { x: 100, y: 100, z: 7 } };
        let sees = |x, y, z| view.contains(Position { x, y, z });
        assert!(sees(92, 94, 7) && sees(109, 107, 7) && !sees(91, 94, 7) && !sees(110, 107, 7) && !sees(109, 108, 7));
        assert!(sees(99, 101, 0) && !sees(98, 101, 0) && !sees(100, 100, 8));
        let floors = |z| View { center: Position { x: 0, y: 0, z } }.floors();
        assert_eq!([0, 7, 8, 14, 15].map(floors), [(0, 7), (0, 7), (6, 10), (12, 15), (13, 15)]);
    }
}
