// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What an NPC sells and buys: the list, how many of each can be traded and what it costs. The server has the last word.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use kinetix_assets::{Appearances, Flags};
use kinetix_protocol::{Message, Shop, Ware};
use kinetix_state::State;
use kinetix_ui::Value;

use super::steps::{amount_at, place_of, stepped};
use crate::stage::Stage;

const DATA: &str = "shop";
/// What the player does in the window.
const TRADE: &str = "trade";
/// What the player chose for every shop.
pub const OPTIONS: &str = "layout.shop";
/// Kinds of what is only a number.
const BANK: u8 = 0;
const PURSE: u8 = 1;
/// Lines of the list. No shop has as many.
const MOST_WARES: usize = 1_000;
/// In one deal.
const MOST_STACKED: u64 = 10_000;
const MOST_APART: u64 = 100;
/// What a shopping bag costs and weighs, and what goes in it.
const BAG_PRICE: u64 = 20;
const BAG_WEIGHT: u64 = 1_800;
const BAG_PLACES: u64 = 20;
const STACK: u64 = 100;
/// Places of what is worn.
const WORN: std::ops::RangeInclusive<u8> = 1..=10;

/// What decides how many can be bought.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Means {
    money: u64,
    capacity: u64,
    ignores_capacity: bool,
    in_bags: bool,
}

/// What the window shows follows this.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Given {
    is_selling: bool,
    order: String,
    search: String,
    means: Means,
    sells_worn: bool,
    worn: Vec<u16>,
    cash: (u64, u64),
}

#[derive(Default)]
pub struct Counter {
    shop: Option<Shop>,
    /// How many the character has of what the shop buys.
    goods: BTreeMap<u16, u64>,
    is_stale: bool,
    /// The list is empty for a moment, so that the next one begins at its top.
    is_cleared: bool,
    given: Option<Given>,
    chosen: Option<(u16, u8)>,
    amount: u32,
    place: f64,
}

impl Counter {
    pub fn is_open(&self) -> bool {
        self.shop.is_some()
    }

    /// Who sells.
    pub fn name(&self) -> Option<&str> {
        self.shop.as_ref().map(|shop| shop.npc.as_str())
    }

    pub fn hear(&mut self, message: &Message) {
        match message {
            Message::Shop(shop) => {
                // The same one again is only brought up to date.
                let is_same = self.shop.as_ref().is_some_and(|open| open.npc == shop.npc);
                self.shop = Some((**shop).clone());
                self.is_stale = true;
                if !is_same {
                    (self.given, self.chosen, self.amount) = (None, None, 0);
                }
            }
            Message::Goods(goods) => {
                self.goods = goods.iter().map(|(item, count)| (*item, u64::from(*count))).collect();
                self.is_stale = true;
            }
            Message::ShopClosed => self.shop = None,
            _ => {}
        }
    }

    /// Nothing is seen before the next step.
    pub fn is_waiting(&self) -> bool {
        self.is_cleared
    }

    pub fn close(&mut self, stage: &mut Stage) {
        *self = Self::default();
        stage.change(DATA, Value::Nil);
        stage.change(TRADE, Value::Nil);
    }

    pub fn update(&mut self, state: &State, files: &Appearances, stage: &mut Stage) {
        let Some(shop) = self.shop.take() else {
            if self.given.is_some() {
                self.close(stage);
            }
            return;
        };
        if self.given.is_none() {
            stage.change(TRADE, Value::map([("side", "buy".into()), ("search", "".into())]));
        }
        let given = read(&shop, state, stage);
        let turned = self.given.as_ref().is_some_and(|before| before.is_selling != given.is_selling);
        if turned {
            // ASSUMED(15.40): nothing is chosen on the other side yet.
            stage.change("trade.search", "".into());
            stage.change("trade.chosen", Value::Nil);
            stage.change("shop.wares", Value::List(Vec::new()));
            self.given = Some(Given { search: String::new(), ..given });
            (self.is_cleared, self.is_stale) = (true, true);
        } else {
            let is_new = std::mem::take(&mut self.is_stale) || self.given.as_ref() != Some(&given);
            self.is_cleared = false;
            if is_new {
                self.show(&shop, &given, files, stage);
            }
            self.choose(&shop, &given, files, is_new, stage);
            self.given = Some(given);
        }
        self.shop = Some(shop);
    }

    fn most(&self, ware: &Ware, given: &Given, files: &Appearances) -> u64 {
        let is_stacked = is_stacked(ware, files);
        if !given.is_selling {
            return most_bought(ware, given.means, is_stacked);
        }
        let mut count = self.goods.get(&ware.item).copied().unwrap_or_default();
        if !given.sells_worn && given.worn.iter().any(|worn| is_same(*worn, ware.item, files)) {
            count = count.saturating_sub(1);
        }
        count.min(if is_stacked { MOST_STACKED } else { MOST_APART })
    }

    fn show(&self, shop: &Shop, given: &Given, files: &Appearances, stage: &mut Stage) {
        let price = |ware: &Ware| if given.is_selling { ware.pays } else { ware.asks };
        let search = given.search.trim().to_lowercase();
        let is_seen = |ware: &&Ware| price(ware) > 0 && ware.name.to_lowercase().contains(&search);
        let mut wares: Vec<_> = shop.wares.iter().filter(is_seen).collect();
        wares.sort_by_cached_key(|ware| {
            let first = match given.order.as_str() {
                "price" => price(ware),
                "weight" => ware.weight,
                _ => 0,
            };
            let count = if given.order == "amount" { self.goods.get(&ware.item).copied().unwrap_or(0) } else { 0 };
            (first, Reverse(count), ware.name.to_lowercase(), ware.item)
        });
        wares.truncate(MOST_WARES);
        let shown = wares.into_iter().map(|ware| {
            Value::map([
                ("key", key(ware).into()),
                ("number", u32::from(ware.item).into()),
                ("fluid", u32::from(ware.fluid).into()),
                ("item", picture(ware)),
                ("name", ware.name.as_str().into()),
                ("price", price(ware).into()),
                ("weight", weight(ware.weight).map_or(Value::Nil, Value::Text)),
                ("state", if self.most(ware, given, files) > 0 { "ready" } else { "missing" }.into()),
            ])
        });
        let is_gold = shop.currency_name.is_empty();
        let currency = if is_gold { files.name(shop.currency) } else { &shop.currency_name };
        let item = [("id", u32::from(shop.currency).into()), ("amount", 250_u32.into())];
        for (path, value) in [
            ("shop.wares", Value::List(shown.collect())),
            ("shop.side", if given.is_selling { "sell" } else { "buy" }.into()),
            ("shop.currency", if shop.currency == 0 { Value::Nil } else { Value::map(item) }),
            ("shop.currency-name", currency.into()),
            ("shop.is-gold", is_gold.into()),
            // ASSUMED(15.40): in the language of the game, as the names of the wares.
            ("shop.paid-with", if is_gold { "gold" } else { currency }.into()),
            ("shop.balance", Value::Number(given.means.money as f64)),
            ("shop.cash", Value::Number(given.cash.0 as f64)),
            ("shop.bank", Value::Number(given.cash.1 as f64)),
        ] {
            stage.change(path, value);
        }
    }

    /// Follows what is chosen and how many of it.
    fn choose(&mut self, shop: &Shop, given: &Given, files: &Appearances, mut is_new: bool, stage: &mut Stage) {
        let wanted = stage.text("trade.chosen");
        let ware = shop.wares.iter().find(|ware| !wanted.is_empty() && key(ware) == wanted);
        let most = ware.map_or(0, |ware| self.most(ware, given, files)) as u32;
        let chosen = ware.map(|ware| (ware.item, ware.fluid));
        let mut amount = stage.number("trade.amount").map_or(self.amount, |amount| amount as u32);
        let (place, steps) = (stage.number("trade.place"), stage.number("trade.steps").unwrap_or_default());
        is_new |= amount != self.amount;
        let mut own_place = None;
        if chosen != self.chosen {
            self.chosen = chosen;
            amount = if given.is_selling { most } else { most.min(1) };
            is_new = true;
        } else if steps != 0.0 {
            // With keys held it goes by as many as they say.
            let is_plain = steps.abs() <= 1.0;
            amount = if is_plain { stepped(amount, most, steps > 0.0) } else { (f64::from(amount) + steps) as u32 };
            is_new = true;
        } else if let Some(place) = place.filter(|place| *place != self.place) {
            amount = amount_at(place, most);
            (own_place, is_new) = (Some(place), true);
        }
        if !is_new {
            return;
        }
        if given.is_selling && amount == 0 {
            amount = most;
        }
        amount = amount.clamp(most.min(1), most);
        // It stays where it was carried to, even if other places near it mean the same.
        self.place = own_place.unwrap_or_else(|| place_of(amount, most));
        self.amount = amount;
        let total = ware.map_or(0, |ware| {
            let price = if given.is_selling { ware.pays } else { ware.asks };
            u64::from(amount) * u64::from(price) + given.bags(amount, is_stacked(ware, files)) * BAG_PRICE
        });
        let shown = ware.map(|ware| {
            Value::map([
                ("item", picture(ware)),
                ("name", ware.name.as_str().into()),
                ("number", u32::from(ware.item).into()),
                ("fluid", u32::from(ware.fluid).into()),
            ])
        });
        for (path, value) in [
            ("shop.chosen", shown.unwrap_or_default()),
            ("shop.most", most.into()),
            ("shop.least", most.min(1).into()),
            ("shop.total", Value::Number(total as f64)),
            ("trade.amount", amount.into()),
            ("trade.place", Value::Number(self.place)),
            ("trade.steps", Value::Number(0.0)),
        ] {
            stage.change(path, value);
        }
    }
}

impl Given {
    fn bags(&self, amount: u32, is_stacked: bool) -> u64 {
        if self.is_selling || !self.means.in_bags {
            return 0;
        }
        let places = if is_stacked { u64::from(amount).div_ceil(STACK) } else { amount.into() };
        places.div_ceil(BAG_PLACES)
    }
}

fn read(shop: &Shop, state: &State, stage: &Stage) -> Given {
    let option = |name: &str| stage.is_true(&format!("{OPTIONS}.{name}"));
    let is_selling = stage.text("trade.side") == "sell";
    let is_gold = shop.currency_name.is_empty();
    let cash = (state.resource(PURSE), state.resource(BANK));
    let money = if is_gold { cash.0.saturating_add(cash.1) } else { state.carried(shop.currency, None).into() };
    Given {
        is_selling,
        order: stage.text(&format!("{OPTIONS}.{}-order", if is_selling { "sell" } else { "buy" })),
        search: stage.text("trade.search"),
        means: Means {
            money,
            capacity: state.player().free_capacity.into(),
            ignores_capacity: option("ignores-capacity"),
            // Only gold pays for the bags.
            in_bags: is_gold && option("in-bags"),
        },
        sells_worn: option("sells-worn"),
        worn: WORN.filter_map(|slot| state.worn(slot)).map(|item| item.id).collect(),
        cash,
    }
}

/// As many as the money and the capacity let, with the bags if they are wanted.
fn most_bought(ware: &Ware, means: Means, is_stacked: bool) -> u64 {
    let (price, weight) = (u64::from(ware.asks), u64::from(ware.weight));
    let fits = |has: u64, each: u64, bag: u64| {
        if !means.in_bags {
            return has.checked_div(each).unwrap_or(u64::MAX);
        }
        let group = BAG_PLACES * if is_stacked { STACK } else { 1 };
        let whole = each * group + bag;
        // What is left also goes in a bag, which has to be paid.
        let more = (has % whole).saturating_sub(bag).checked_div(each).unwrap_or(group);
        (has / whole).saturating_mul(group).saturating_add(more)
    };
    let by_money = fits(means.money, price, BAG_PRICE);
    let by_weight =
        if means.ignores_capacity || weight == 0 { u64::MAX } else { fits(means.capacity, weight, BAG_WEIGHT) };
    by_money.min(by_weight).min(if is_stacked { MOST_STACKED } else { MOST_APART })
}

fn is_stacked(ware: &Ware, files: &Appearances) -> bool {
    files.object(ware.item).is_some_and(|object| object.flags.has(Flags::COUNTED))
}

/// What is worn may be another object while it is.
fn is_same(worn: u16, item: u16, files: &Appearances) -> bool {
    worn == item || files.object(worn).is_some_and(|object| object.unworn == item && item != 0)
}

fn key(ware: &Ware) -> String {
    format!("{}-{}", ware.item, ware.fluid)
}

fn picture(ware: &Ware) -> Value {
    Value::map([("id", u32::from(ware.item).into()), ("amount", u32::from(ware.fluid.max(1)).into())])
}

/// In ounces. Nothing for what does not weigh.
fn weight(weight: u32) -> Option<String> {
    (weight > 0).then(|| format!("{}.{:02}", weight / 100, weight % 100))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ware(asks: u32, weight: u32) -> Ware {
        Ware { item: 1, fluid: 0, name: "rope".into(), weight, asks, pays: 0 }
    }

    #[test]
    fn money_and_capacity_say_how_many_are_bought() {
        let means = Means { money: 1_000, capacity: 9_000, ignores_capacity: false, in_bags: false };
        assert_eq!(most_bought(&ware(50, 100), means, false), 20);
        assert_eq!(most_bought(&ware(50, 1_800), means, false), 5);
        assert_eq!(most_bought(&ware(50, 1_800), Means { ignores_capacity: true, ..means }, false), 20);
        assert_eq!(most_bought(&ware(1, 0), means, false), 100);
        assert_eq!(most_bought(&ware(1, 0), means, true), 1_000);
        assert_eq!(most_bought(&ware(1, 0), Means { money: u64::MAX, ..means }, true), 10_000);
    }

    #[test]
    fn a_bag_is_paid_and_carried_too() {
        let means = Means { money: 1_020, capacity: 100_000, ignores_capacity: false, in_bags: true };
        assert_eq!(most_bought(&ware(50, 100), means, false), 20);
        assert_eq!(most_bought(&ware(50, 100), Means { money: 1_039, ..means }, false), 20);
        // The second bag, and one thing in it.
        assert_eq!(most_bought(&ware(50, 100), Means { money: 1_090, ..means }, false), 21);
        assert_eq!(most_bought(&ware(50, 100), Means { money: 69, ..means }, false), 0);
        assert_eq!(most_bought(&ware(50, 100), Means { capacity: 3_800, ..means }, false), 20);
        assert_eq!(most_bought(&ware(50, 100), Means { capacity: 2_100, ..means }, false), 3);
    }
}
