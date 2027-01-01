// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Things as the market sorts them: of which kind each one is, and who can use it or buys it.

mod catalogue;

pub use catalogue::{Catalogue, Stock, has_tier};
use kinetix_assets::{Appearances, Market};
use kinetix_ui::Value;

use crate::containers::KINDS;
use crate::stage::Stage;

/// Every kind, and every kind of weapon.
pub const ALL: &str = "all";
const WEAPONS: &str = "weapons";
const ARMS: [&str; 7] = ["ammunition", "axes", "clubs", "distance", "swords", "wands", "fists"];
const COINS: [u16; 3] = [3031, 3035, 3043];
const NO_MARKET: Market = Market { kind: 0, id: 0, level: 0, vocations: 0, is_two_handed: false, class: 0 };

/// What is seen of a list of things.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Filter {
    /// By its name, or `ALL`. Nothing is of an empty one.
    pub kind: String,
    /// In small letters.
    pub search: String,
    /// Who buys it. Empty for anyone.
    pub buyer: String,
    /// The character that has to be able to use it.
    pub level: Option<u16>,
    pub vocation: Option<u8>,
    pub one_handed: bool,
    pub two_handed: bool,
    /// How far its tier goes.
    pub class: Option<u8>,
}

impl Filter {
    /// Whether there may be weapons of one and of two hands among what is seen.
    pub fn has_arms(&self) -> bool {
        self.kind == WEAPONS || self.kind == ALL || ARMS.contains(&self.kind.as_str())
    }

    pub fn allows(&self, id: u16, files: &Appearances) -> bool {
        let market = files.trade(id).market.unwrap_or(NO_MARKET);
        let kind = kind_of(id, files);
        let is_arm = ARMS.contains(&kind);
        let is_kind = self.kind == ALL || self.kind == kind || (self.kind == WEAPONS && is_arm);
        is_kind
            && (self.search.is_empty() || files.name(id).to_lowercase().contains(&self.search))
            && (self.buyer.is_empty() || files.is_bought_by(id, &self.buyer))
            && self.level.is_none_or(|level| level >= market.level)
            && self.vocation.is_none_or(|own| market.vocations == 0 || market.vocations >> (own % 8) & 1 == 1)
            && (!self.one_handed || (is_arm && !market.is_two_handed))
            && (!self.two_handed || (is_arm && market.is_two_handed))
            && self.class.is_none_or(|class| class == market.class)
    }
}

pub fn kind_of(id: u16, files: &Appearances) -> &'static str {
    match files.trade(id).market {
        Some(market) => KINDS.get(usize::from(market.kind)).copied().unwrap_or("unknown"),
        None if COINS.contains(&id) => "gold",
        None => "unassigned",
    }
}

/// Without the one that a character gets when it is promoted.
pub fn vocation(number: u8) -> u8 {
    number % 10
}

/// The names of all the kinds, as they are read in this language.
// ASSUMED(15.40): by name.
pub fn kinds(has_everything: bool, stage: &Stage) -> Vec<&'static str> {
    let text = |name: &str| stage.interface.translate(&format!("container.kinds.{name}"), &[]);
    let known = KINDS.into_iter().filter(|name| match *name {
        "unknown" => false,
        "gold" | "unassigned" => has_everything,
        _ => true,
    });
    let mut kinds: Vec<_> = known.chain([WEAPONS]).collect();
    kinds.sort_by_cached_key(|name| text(name));
    kinds
}

pub fn listed(names: impl IntoIterator<Item = impl Into<String>>) -> Value {
    Value::List(names.into_iter().map(|name| Value::Text(name.into())).collect())
}

/// Who buys something, by name, after the choice of nobody.
pub fn buyers(files: &Appearances) -> Value {
    let mut names = files.buyers();
    names.sort_unstable();
    listed([""].into_iter().chain(names))
}

/// As much as fits in the place of a thing.
// ASSUMED(15.40): how the large ones are written.
pub fn short(amount: u32) -> String {
    match amount {
        0..10_000 => amount.to_string(),
        10_000..1_000_000 => format!("{}k", amount / 1_000),
        _ => format!("{}kk", amount / 1_000_000),
    }
}

#[cfg(test)]
pub(crate) mod tests;
