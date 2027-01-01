// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the work on gems and mods takes, and why it cannot be done.

use kinetix_ui::{Interface, Value};

use super::words::Words;

/// What the player has for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Means {
    pub has_premium: bool,
    /// The character is in a protection zone.
    pub can_change: bool,
    pub gold: u64,
    /// Lesser and greater.
    pub fragments: [u64; 2],
    /// Gems that were not revealed, by their quality.
    pub unrevealed: [u64; 3],
}

/// Gold and fragments, which are the greater ones for what is supreme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Price {
    pub gold: u64,
    pub fragments: u64,
    pub is_greater: bool,
}

const THOUSAND: u64 = 1_000;

/// By the quality of the gem.
const REVEAL: [u64; 3] = [125 * THOUSAND, 1_000 * THOUSAND, 6_000 * THOUSAND];
/// By the place in the gem: gold and fragments.
const RESHAPE: [(u64, u64); 3] = [(125 * THOUSAND, 1), (1_000 * THOUSAND, 2), (5_000 * THOUSAND, 3)];
/// From each grade to the next.
const IMPROVE_BASIC: [(u64, u64); 3] = [(2_000 * THOUSAND, 5), (5_000 * THOUSAND, 15), (30_000 * THOUSAND, 30)];
const IMPROVE_SUPREME: [(u64, u64); 3] = [(5_000 * THOUSAND, 5), (12_500 * THOUSAND, 15), (75_000 * THOUSAND, 30)];

pub fn of_reveal(quality: usize) -> u64 {
    REVEAL.get(quality).copied().unwrap_or_default()
}

pub fn of_reshape(place: usize) -> Option<Price> {
    let &(gold, fragments) = RESHAPE.get(place)?;
    Some(Price { gold, fragments, is_greater: place == super::mods::SUPREME })
}

/// `None` when it already has the best grade.
pub fn of_improving(is_supreme: bool, grade: u8) -> Option<Price> {
    let steps = if is_supreme { IMPROVE_SUPREME } else { IMPROVE_BASIC };
    let &(gold, fragments) = steps.get(usize::from(grade))?;
    Some(Price { gold, fragments, is_greater: is_supreme })
}

impl Means {
    pub fn fragments_of(&self, price: Price) -> u64 {
        let [lesser, greater] = self.fragments;
        if price.is_greater { greater } else { lesser }
    }

    pub fn can_pay(&self, price: Price) -> bool {
        self.gold >= price.gold && self.fragments_of(price) >= price.fragments
    }
}

/// How wide a number is, in the letters of the client.
fn width(text: &str) -> f64 {
    let of = |letter: char| match letter {
        '0'..='9' | 'k' => 8.0,
        _ => 4.0,
    };
    text.chars().map(of).sum()
}

/// The longest way to write a price that fits: whole, in thousands or in millions.
pub fn fitting(amount: u64, room: f64, interface: &Interface) -> String {
    let written = |amount: u64, unit: &str| format!("{}{unit}", interface.number(amount as f64));
    let ways = [(1, ""), (THOUSAND, " k"), (THOUSAND * THOUSAND, " kk")].into_iter();
    let mut ways = ways.take_while(|(of, _)| *of == 1 || amount >= *of).map(|(of, unit)| written(amount / of, unit));
    let mut way = ways.next().unwrap_or_default();
    while width(&way) > room
        && let Some(shorter) = ways.next()
    {
        way = shorter;
    }
    way
}

impl Words<'_> {
    /// An amount to be paid, in a place with this much room for the letters.
    pub fn cost(&self, amount: u64, own: u64, room: f64) -> Value {
        Value::map([("text", fitting(amount, room, self.interface).into()), ("short", (own < amount).into())])
    }

    pub fn amount(&self, amount: u64) -> Value {
        self.interface.number(amount as f64).into()
    }

    /// The reasons that are true, one in each line.
    pub fn reasons<const N: usize>(&self, all: [(bool, &str); N]) -> String {
        all.into_iter().filter(|(is_true, _)| *is_true).map(|(_, key)| self.text(key)).collect::<Vec<_>>().join("\n")
    }
}

/// One reason under another.
pub fn joined(all: impl IntoIterator<Item = String>) -> String {
    all.into_iter().filter(|one| !one.is_empty()).collect::<Vec<_>>().join("\n")
}
