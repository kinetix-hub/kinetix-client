// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a hunt takes with it, and when there is so little left that the character goes to the town.

pub const MOST_SUPPLIES: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Supply {
    pub item: Option<u16>,
    /// With fewer than these it goes to the town.
    pub least: u32,
    /// It buys until there are so many.
    pub most: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Supplies {
    pub rows: [Supply; MOST_SUPPLIES],
    /// Also goes when it can carry less than this, in ounces.
    pub minds_capacity: bool,
    pub capacity: u32,
}

impl Supplies {
    /// The ones that are something, with what it is.
    pub fn chosen(&self) -> impl Iterator<Item = (u16, &Supply)> {
        self.rows.iter().filter_map(|row| Some((row.item?, row)))
    }

    pub fn has(&self, item: u16) -> bool {
        self.chosen().any(|(own, _)| own == item)
    }

    pub fn is_short(&self, amount: &dyn Fn(u16) -> u32) -> bool {
        self.chosen().any(|(item, row)| amount(item) < row.least)
    }

    /// Time to go to the town. `free` is what can still be carried, in hundredths of an ounce.
    pub fn sends_away(&self, amount: &dyn Fn(u16) -> u32, free: u32) -> bool {
        self.is_short(amount) || (self.minds_capacity && free < self.capacity.saturating_mul(100))
    }
}
