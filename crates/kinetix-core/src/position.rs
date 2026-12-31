// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

/// Floors go from 0, the highest, to 15.
pub const FLOORS: u8 = 16;
/// The one at the level of the sea. Higher numbers are underground.
pub const GROUND_FLOOR: u8 = 7;

/// A tile of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Position {
    // The order of the fields is the one tiles are sorted in: by floor, line and column.
    pub z: u8,
    pub y: u16,
    pub x: u16,
}

impl Position {
    /// The position some tiles away, or `None` outside the map.
    pub fn moved(self, x: i32, y: i32, z: i32) -> Option<Self> {
        Some(Self {
            x: u16::try_from(i32::from(self.x) + x).ok()?,
            y: u16::try_from(i32::from(self.y) + y).ok()?,
            z: u8::try_from(i32::from(self.z) + z).ok().filter(|z| *z < FLOORS)?,
        })
    }
}

/// Where a creature looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    North,
    East,
    #[default]
    South,
    West,
}

impl Direction {
    /// In the order of their numbers.
    pub const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];
}
