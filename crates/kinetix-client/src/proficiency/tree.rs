// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How far a character is with a weapon.

use kinetix_assets::{Appearances, Market, Proficiencies, Tree};
use kinetix_protocol::WeaponSkill;

/// The experience for each level. What masters a weapon is further ahead in the same list.
const USUAL: [u32; 9] = [1_750, 25_000, 100_000, 400_000, 2_000_000, 8_000_000, 30_000_000, 60_000_000, 90_000_000];
const OF_KNIGHTS: [u32; 9] = [1_250, 20_000, 80_000, 300_000, 1_500_000, 6_000_000, 20_000_000, 40_000_000, 60_000_000];
const OF_CROSSBOWS: [u32; 9] = [600, 8_000, 30_000, 150_000, 650_000, 2_500_000, 10_000_000, 20_000_000, 30_000_000];
/// The vocations of a weapon that only knights use.
const KNIGHTS: u8 = 1 << 1;
/// How many lines after the one of the last level the mastery is.
const TO_MASTERY: usize = 2;

/// A weapon, what it teaches and what the character learned.
#[derive(Clone, Copy)]
pub struct Learned<'a> {
    pub weapon: u16,
    pub tree: &'a Tree,
    pub skill: Option<&'a WeaponSkill>,
    curve: &'static [u32; 9],
}

impl<'a> Learned<'a> {
    /// `None` for what teaches nothing.
    pub fn of(
        weapon: u16,
        skill: Option<&'a WeaponSkill>,
        files: &Appearances,
        trees: &'a Proficiencies,
    ) -> Option<Self> {
        let trade = files.trade(weapon);
        let training = trade.training?;
        let is_of_knights = trade.market.is_some_and(|market: Market| market.vocations == KNIGHTS);
        let curve = match (training.is_crossbow, is_of_knights) {
            (true, _) => &OF_CROSSBOWS,
            (false, true) => &OF_KNIGHTS,
            (false, false) => &USUAL,
        };
        Some(Self { weapon, tree: trees.find(training.tree)?, skill, curve })
    }

    pub fn experience(&self) -> u32 {
        self.skill.map_or(0, |skill| skill.experience)
    }

    /// What each level needs, from nothing.
    pub fn needs(&self) -> impl Iterator<Item = u32> {
        self.curve.iter().copied().take(self.tree.levels.len())
    }

    pub fn mastery(&self) -> u32 {
        let at = (self.tree.levels.len() + TO_MASTERY - 1).min(self.curve.len() - 1);
        self.curve.get(at).copied().unwrap_or(u32::MAX)
    }

    /// How many levels were reached.
    pub fn level(&self) -> usize {
        self.needs().take_while(|need| *need <= self.experience()).count()
    }

    pub fn is_mastered(&self) -> bool {
        self.experience() >= self.mastery()
    }

    /// The experience of the last level that was reached, and of what comes next.
    pub fn step(&self) -> (u32, u32) {
        self.step_at(self.experience())
    }

    pub fn step_at(&self, experience: u32) -> (u32, u32) {
        let level = self.needs().take_while(|need| *need <= experience).count();
        let before = level.checked_sub(1).and_then(|last| self.needs().nth(last)).unwrap_or_default();
        (before, self.needs().nth(level).unwrap_or_else(|| self.mastery()))
    }

    /// How much of each level was done, from 0 to 100.
    pub fn shares(&self) -> Vec<f64> {
        let mut before = 0;
        let share = |need: u32| {
            let (from, to) = (std::mem::replace(&mut before, need), need);
            share(self.experience(), from, to)
        };
        self.needs().map(share).collect()
    }
}

/// How far a number is between two others, from 0 to 100.
pub fn share(now: u32, from: u32, to: u32) -> f64 {
    let whole = f64::from(to.saturating_sub(from)).max(1.0);
    (f64::from(now.saturating_sub(from)) / whole * 100.0).min(100.0)
}
