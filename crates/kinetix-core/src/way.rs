// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use crate::{Direction, Position};

/// Where a step goes: to one of the eight tiles around.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    North,
    East,
    South,
    West,
    NorthEast,
    SouthEast,
    SouthWest,
    NorthWest,
}

impl Way {
    pub const ALL: [Self; 8] = [
        Self::North,
        Self::East,
        Self::South,
        Self::West,
        Self::NorthEast,
        Self::SouthEast,
        Self::SouthWest,
        Self::NorthWest,
    ];

    /// Tiles to the east and to the south.
    pub fn offset(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::East => (1, 0),
            Self::South => (0, 1),
            Self::West => (-1, 0),
            Self::NorthEast => (1, -1),
            Self::SouthEast => (1, 1),
            Self::SouthWest => (-1, 1),
            Self::NorthWest => (-1, -1),
        }
    }

    /// The step from a tile to one next to it, on the same floor.
    pub fn between(from: Position, to: Position) -> Option<Self> {
        let offset = (i32::from(to.x) - i32::from(from.x), i32::from(to.y) - i32::from(from.y));
        Self::ALL.into_iter().find(|way| from.z == to.z && way.offset() == offset)
    }

    pub fn is_diagonal(self) -> bool {
        let (x, y) = self.offset();
        x != 0 && y != 0
    }

    /// Where who goes this way looks. Diagonally, it is to the side.
    pub fn facing(self) -> Direction {
        match self.offset() {
            (1, _) => Direction::East,
            (-1, _) => Direction::West,
            (_, -1) => Direction::North,
            _ => Direction::South,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_goes_only_to_a_neighbour_on_the_same_floor() {
        let from = Position { x: 100, y: 100, z: 7 };
        for way in Way::ALL {
            let (x, y) = way.offset();
            assert_eq!(Way::between(from, from.moved(x, y, 0).unwrap()), Some(way));
            assert_eq!(way.is_diagonal(), x * y != 0);
        }
        for (x, y, z) in [(0, 0, 0), (2, 0, 0), (1, 0, 1), (0, 1, -1)] {
            assert_eq!(Way::between(from, from.moved(x, y, z).unwrap()), None);
        }
        assert_eq!((Way::NorthWest.facing(), Way::SouthEast.facing()), (Direction::West, Direction::East));
    }
}
