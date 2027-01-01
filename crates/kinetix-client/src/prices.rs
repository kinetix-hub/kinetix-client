// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What things are worth, for the loot and for the supplies. The player chooses it for each thing in the Cyclopedia.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use kinetix_assets::Appearances;
use kinetix_protocol::MarketPrice;
use toml::Value as Kind;

use crate::layouts::Layouts;

const COINS: [(u16, u64); 3] = [(3031, 1), (3035, 100), (3043, 10_000)];
/// Where the choices of a character are kept.
const PART: &str = "prices";
/// More than the things that there are.
const MOST_KEPT: usize = 20_000;
/// The most that the field takes.
pub const MOST_PRICE: u32 = 999_999_999;
/// From how much on a thing is of each grade.
const GRADES: [u64; 5] = [1, 1_000, 10_000, 100_000, 1_000_000];
const COLORS: [&str; 5] = ["#aaaaaa", "#00f000", "#20a0ff", "#ff68ff", "#f0f000"];

/// What the player says first, then the market for who chose it, and then what the shopkeepers pay.
#[derive(Clone, Default)]
pub struct Prices {
    pub files: Rc<Appearances>,
    market: HashMap<u16, u64>,
    own: BTreeMap<u16, u32>,
    by_market: BTreeSet<u16>,
    /// Goes up each time that something may be worth another amount.
    pub changes: u32,
}

impl Prices {
    /// Reads what this character chose. What the market said may already be here.
    pub fn open(&mut self, layouts: &Layouts) {
        let kept = layouts.read_own(PART);
        let part = |name: &str| kept.as_ref().and_then(|kept| kept.get(name));
        let number = |kept: &Kind| kept.as_integer().and_then(|number| u32::try_from(number).ok());
        self.own = part("own").and_then(Kind::as_table).into_iter().flatten().take(MOST_KEPT).fold(
            BTreeMap::new(),
            |mut own, (item, price)| {
                if let (Ok(item), Some(price @ 1..=MOST_PRICE)) = (item.parse(), number(price)) {
                    own.insert(item, price);
                }
                own
            },
        );
        let by_market = part("by-market").and_then(Kind::as_array).into_iter().flatten().take(MOST_KEPT);
        self.by_market = by_market.filter_map(|item| u16::try_from(number(item)?).ok()).collect();
        self.changed();
    }

    fn keep(&mut self, layouts: &Layouts) {
        let own = self.own.iter().map(|(item, price)| (item.to_string(), i64::from(*price).into())).collect();
        let by_market = self.by_market.iter().map(|item| i64::from(*item).into()).collect();
        let kept = [("own".to_owned(), Kind::Table(own)), ("by-market".to_owned(), Kind::Array(by_market))];
        let is_empty = self.own.is_empty() && self.by_market.is_empty();
        layouts.keep_own(PART, (!is_empty).then(|| Kind::Table(kept.into_iter().collect())));
        self.changed();
    }

    fn changed(&mut self) {
        self.changes = self.changes.wrapping_add(1);
    }

    pub fn learn(&mut self, prices: &[MarketPrice]) {
        let plain = prices.iter().filter(|price| price.tier.unwrap_or(0) == 0);
        self.market = plain.map(|price| (price.item, price.price)).collect();
        self.changed();
    }

    /// Zero to have none.
    pub fn choose(&mut self, item: u16, price: u32, layouts: &Layouts) {
        let price = price.min(MOST_PRICE);
        let item = self.page_of(item);
        match price {
            0 => self.own.remove(&item),
            _ => self.own.insert(item, price),
        };
        self.keep(layouts);
    }

    pub fn choose_market(&mut self, item: u16, is_by_market: bool, layouts: &Layouts) {
        let item = self.page_of(item);
        match is_by_market {
            true => self.by_market.insert(item),
            false => self.by_market.remove(&item),
        };
        self.keep(layouts);
    }

    /// What the player says that it is worth, or zero.
    pub fn own(&self, item: u16) -> u32 {
        self.own.get(&self.page_of(item)).copied().unwrap_or_default()
    }

    pub fn is_by_market(&self, item: u16) -> bool {
        self.by_market.contains(&self.page_of(item))
    }

    /// What can be had for it.
    pub fn of_loot(&self, item: u16) -> u64 {
        let item = self.page_of(item);
        match self.own.get(&item) {
            Some(own) => (*own).into(),
            None if self.by_market.contains(&item) => self.in_market(item),
            None => self.by_shopkeepers(item),
        }
    }

    // ASSUMED(15.40): the files do not say what coins are worth, and nobody buys them.
    fn by_shopkeepers(&self, item: u16) -> u64 {
        let coin = COINS.iter().find(|(coin, _)| *coin == item).map(|(_, worth)| *worth);
        coin.unwrap_or_else(|| self.files.trade(item).pays.into())
    }

    /// What it was sold for in the market, or zero.
    pub fn in_market(&self, item: u16) -> u64 {
        self.market.get(&item).copied().unwrap_or_default()
    }

    /// What it costs: by the shopkeepers, or what it was sold for when none of them has it.
    pub fn of_supply(&self, item: u16) -> u64 {
        match self.files.trade(item).asks {
            0 => self.in_market(item),
            price => price.into(),
        }
    }

    /// From 0, of what is worth nothing, to 5.
    pub fn grade(&self, item: u16) -> usize {
        grade(self.of_loot(item))
    }

    /// The color of its name among the loot. What is worth nothing has the one of the text.
    pub fn color(&self, item: u16) -> Option<&'static str> {
        COLORS.get(self.grade(item).checked_sub(1)?).copied()
    }

    /// Things that only look different, as a lamp that is lit, have the same page and the same price.
    pub fn page_of(&self, item: u16) -> u16 {
        match self.files.trade(item).page {
            0 => item,
            page => page,
        }
    }
}

pub fn grade(price: u64) -> usize {
    GRADES.partition_point(|least| *least <= price)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Kept;
    use crate::stage::Stage;

    /// 7 is bought for 400 and sold for 900, and 9 is the same as 7.
    fn prices() -> Prices {
        let page = |id: u8| vec![0xE2, 2, 2, 8, id];
        let offer = [&[0xC2, 2, 6, 24, 0x84, 7, 32, 0x90, 3][..], &page(7)].concat();
        let files = crate::wares::tests::files(&[(7, "gem", &offer), (8, "wall", &page(8)), (9, "gem", &page(7))]);
        let mut prices = Prices { files: Rc::new(files), ..Prices::default() };
        let price = |item, tier, price| MarketPrice { item, tier, price };
        prices.learn(&[price(3043, None, 5), price(7, Some(0), 90), price(7, Some(2), 9_000), price(8, Some(1), 4)]);
        prices
    }

    #[test]
    fn what_the_player_says_comes_first() {
        let (mut prices, layouts) = (prices(), Layouts::default());
        assert_eq!([3031, 3035, 3043, 7, 8, 9].map(|item| prices.of_loot(item)), [1, 100, 10_000, 400, 0, 400]);
        assert_eq!([7, 3043].map(|item| prices.of_supply(item)), [900, 5]);
        prices.choose_market(9, true, &layouts);
        prices.choose_market(8, true, &layouts);
        assert_eq!([7, 8, 9].map(|item| prices.of_loot(item)), [90, 0, 90]);
        prices.choose(7, u32::MAX, &layouts);
        assert_eq!((prices.of_loot(9), prices.own(9), prices.is_by_market(7)), (999_999_999, MOST_PRICE, true));
        prices.choose(9, 0, &layouts);
        assert_eq!(prices.of_loot(7), 90);
    }

    #[test]
    fn each_amount_has_its_grade() {
        let amounts = [0, 1, 999, 1_000, 9_999, 10_000, 99_999, 100_000, 999_999, 1_000_000, u64::MAX];
        assert_eq!(amounts.map(grade), [0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5]);
        assert_eq!([8, 7, 3043].map(|item| prices().color(item)), [None, Some("#aaaaaa"), Some("#20a0ff")]);
    }

    #[test]
    fn the_choices_stay_and_a_bad_file_is_not_believed() {
        let folder = std::env::temp_dir().join(format!("kinetix-prices-{}", std::process::id()));
        let given = ["--root", concat!(env!("CARGO_MANIFEST_DIR"), "/../.."), "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&crate::arguments::Arguments::read(given.into_iter()).unwrap()).unwrap();
        let mut entered = || {
            let mut layouts = Layouts::new(Some(Kept::open(Some(folder.clone()))));
            layouts.enter("Ana", &mut stage);
            layouts
        };
        let (layouts, mut first) = (entered(), prices());
        first.choose(7, 1_234, &layouts);
        first.choose_market(8, true, &layouts);
        drop(layouts);
        let (layouts, mut again) = (entered(), prices());
        let before = again.changes;
        again.open(&layouts);
        assert_eq!((again.own(7), again.is_by_market(8), again.is_by_market(7)), (1_234, true, false));
        assert_ne!(again.changes, before);
        let bad: toml::Table =
            "own = { a = 5, 7 = -1, 8 = 'x', 99999 = 4 }\nby-market = ['a', -4, 70000]".parse().unwrap();
        layouts.keep_own(PART, Some(Kind::Table(bad)));
        again.open(&layouts);
        assert!(again.own.is_empty() && again.by_market.is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
