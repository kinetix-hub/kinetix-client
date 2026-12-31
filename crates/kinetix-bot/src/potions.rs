// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The potions that give life or mana, and who can drink each one.

use kinetix_assets::Vocation::{self, Druid, Knight, Monk, Paladin, Sorcerer};

use crate::view::{Obstacle, View};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Potion {
    pub id: u16,
    pub gives_life: bool,
    pub gives_mana: bool,
    pub level: u16,
    /// Empty when anyone can drink it.
    pub vocations: &'static [Vocation],
}

const fn life(id: u16, level: u16, vocations: &'static [Vocation]) -> Potion {
    Potion { id, gives_life: true, gives_mana: false, level, vocations }
}

const fn mana(id: u16, level: u16, vocations: &'static [Vocation]) -> Potion {
    Potion { id, gives_life: false, gives_mana: true, level, vocations }
}

const fn both(id: u16, level: u16) -> Potion {
    Potion { id, gives_life: true, gives_mana: true, level, vocations: &[Paladin, Monk] }
}

/// From the weakest of each kind.
// ASSUMED(15.40): the files of the game do not say who can drink each one. These are the rules of our server.
pub const POTIONS: [Potion; 15] = [
    life(7876, 0, &[]),
    life(266, 0, &[]),
    life(236, 50, &[Knight, Paladin, Monk]),
    life(239, 80, &[Knight]),
    life(7643, 130, &[Knight]),
    life(23375, 200, &[Knight]),
    both(7642, 80),
    both(23374, 130),
    mana(268, 0, &[]),
    mana(237, 50, &[]),
    mana(238, 80, &[]),
    mana(53162, 100, &[Sorcerer, Druid, Paladin, Monk]),
    mana(53163, 130, &[]),
    mana(23373, 130, &[Sorcerer, Druid]),
    mana(53164, 200, &[]),
];

pub fn potion(id: u16) -> Option<&'static Potion> {
    POTIONS.iter().find(|potion| potion.id == id)
}

impl Potion {
    /// Why this character cannot drink it, however many it has.
    pub fn obstacle(&self, view: &View<'_>) -> Option<Obstacle> {
        if !self.vocations.is_empty() && !view.vocation.is_some_and(|own| self.vocations.contains(&own)) {
            Some(Obstacle::OtherVocation)
        } else if view.level < self.level {
            Some(Obstacle::LowLevel)
        } else {
            None
        }
    }
}
