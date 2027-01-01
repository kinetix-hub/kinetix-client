// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What things are worth, for the loot and for the supplies.

use std::collections::HashMap;

use kinetix_assets::Appearances;
use kinetix_protocol::MarketPrice;

const COINS: [(u16, u64); 3] = [(3031, 1), (3035, 100), (3043, 10_000)];

/// By the shopkeepers; what none of them trades is worth what it was sold for in the market.
///
/// The official client also lets the player choose for each thing, in the Cyclopedia, which is not here yet.
#[derive(Default)]
pub struct Prices {
    market: HashMap<u16, u64>,
}

impl Prices {
    pub fn learn(&mut self, prices: &[MarketPrice]) {
        let plain = prices.iter().filter(|price| price.tier.unwrap_or(0) == 0);
        self.market = plain.map(|price| (price.item, price.price)).collect();
    }

    /// What can be had for it.
    pub fn of_loot(&self, item: u16, files: &Appearances) -> u64 {
        let coin = COINS.iter().find(|(coin, _)| *coin == item).map(|(_, worth)| *worth);
        self.or_market(item, coin.unwrap_or_else(|| files.trade(item).pays.into()))
    }

    /// What it was sold for in the market, or zero.
    pub fn in_market(&self, item: u16) -> u64 {
        self.market.get(&item).copied().unwrap_or_default()
    }

    /// What it costs.
    pub fn of_supply(&self, item: u16, files: &Appearances) -> u64 {
        self.or_market(item, files.trade(item).asks.into())
    }

    fn or_market(&self, item: u16, price: u64) -> u64 {
        match price {
            0 => self.in_market(item),
            price => price,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coins_are_known_and_the_rest_comes_from_the_market() {
        let files = Appearances::read(&[]).unwrap();
        let mut prices = Prices::default();
        let price = |item, tier, price| MarketPrice { item, tier, price };
        prices.learn(&[price(3043, None, 5), price(7, Some(0), 90), price(7, Some(2), 9_000), price(8, Some(1), 4)]);
        assert_eq!([3031, 3035, 3043, 7, 8].map(|item| prices.of_loot(item, &files)), [1, 100, 10_000, 90, 0]);
        assert_eq!(prices.of_supply(7, &files), 90);
    }
}
