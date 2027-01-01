// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The market: the offers of each kind of thing, the own ones and what was dealt. The server makes every deal.

mod sums;

use jiff::Timestamp;
use jiff::tz::TimeZone;
use kinetix_assets::{Appearances, Flags};
use kinetix_protocol::{MARKET_TEXTS, MarketDay, MarketDetails, Message, Offer, OfferEnd, OfferId, OfferPage, Order};
use kinetix_script::GameCommand;
use kinetix_state::State;
use kinetix_ui::Value;

use crate::stage::Stage;
use crate::wares::{Catalogue, Stock, has_tier};
use sums::{HIGHEST_TOTAL, fee, most_to_make, packed, packet};

const WINDOW: &str = "market";
const DATA: &str = "market";
/// What the player does in the window.
const CHOICE: &str = "market-choice";
/// Of the numbers that the server gives to what is only counted: what the character has in the bank and what it carries.
const BANK: u8 = 0;
const CASH: u8 = 1;
const MOST_OWN: u8 = 100;
/// Offers of each side that are seen, from the best one.
const MOST_SHOWN: usize = 300;
/// What the texts of the server are about, in its order.
const TEXTS: [&str; MARKET_TEXTS] = [
    "armor",
    "attack",
    "capacity",
    "defence",
    "description",
    "expires",
    "protection",
    "level",
    "magic-level",
    "vocations",
    "spell",
    "skills",
    "charges",
    "weapon",
    "weight",
    "augments",
    "imbuements",
    "magic-shield",
    "cleave",
    "reflection",
    "perfect-shot",
    "class",
    "bond",
    "mantra",
    "imbuement",
    "tier",
];

/// The offers of one page.
#[derive(Debug, Default)]
struct Sides {
    buys: Vec<Offer>,
    sells: Vec<Offer>,
}

impl Sides {
    fn of(&self, sells: bool) -> &[Offer] {
        if sells { &self.sells } else { &self.buys }
    }
}

/// What changes what the window counts.
#[derive(Debug, Clone, PartialEq)]
struct Given {
    chosen: Option<(u16, Option<u8>)>,
    page: String,
    picked: [String; 2],
    money: u64,
    coins: u32,
    is_selling: bool,
    price: u64,
    amounts: [u32; 3],
    language: String,
}

pub struct Market {
    /// What the character could sell. Nothing while the market is closed.
    goods: Option<Stock>,
    own: u8,
    sides: Sides,
    details: Option<Box<MarketDetails>>,
    is_new: bool,
    are_goods_new: bool,
    is_open: bool,
    catalogue: Catalogue,
    given: Option<Given>,
    /// What the menu of a thing asked for, which opens the window.
    asked: Option<(u16, u8)>,
}

impl Default for Market {
    fn default() -> Self {
        Self {
            goods: None,
            own: 0,
            sides: Sides::default(),
            details: None,
            is_new: false,
            are_goods_new: false,
            is_open: false,
            catalogue: Catalogue::new(DATA, CHOICE),
            given: None,
            asked: None,
        }
    }
}

impl Market {
    pub fn hear(&mut self, message: &Message) {
        match message {
            Message::Market { own, goods } => {
                self.own = *own;
                self.goods = Some(goods.iter().map(|one| ((one.id, one.tier), one.amount)).collect());
                (self.is_new, self.are_goods_new) = (true, true);
            }
            Message::MarketClosed => self.goods = None,
            Message::MarketDetails(details) => (self.details, self.is_new) = (Some(details.clone()), true),
            Message::Offers { page, buys, sells } => {
                if let OfferPage::Of { id, tier } = *page
                    && self.given.as_ref().is_none_or(|given| given.chosen.is_none())
                {
                    self.asked = Some((id, tier));
                }
                let (mut buys, mut sells) = (buys.clone(), sells.clone());
                // ASSUMED(15.40): the best offer for who looks at it is the first one.
                buys.sort_by_key(|offer| (std::cmp::Reverse(offer.price), offer.id.time));
                sells.sort_by_key(|offer| (offer.price, offer.id.time));
                (self.sides, self.is_new) = (Sides { buys, sells }, true);
            }
            _ => {}
        }
    }

    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        stage.change(DATA, Value::Nil);
        stage.change(CHOICE, Value::Nil);
        *self = Self::default();
    }

    /// Does what the window asked for. `None` when it is not about this.
    pub fn order_of(&self, command: GameCommand, stage: &Stage) -> Option<Order> {
        let given = self.given.as_ref().filter(|_| self.is_open)?;
        let amount = |place: usize| given.amounts.get(place).and_then(|amount| u16::try_from(*amount).ok());
        Some(match command {
            GameCommand::AcceptOffer { sells } => {
                let offer = self.picked(given, sells)?;
                Order::AcceptOffer(offer.id, amount(sells.into()).filter(|amount| *amount > 0)?)
            }
            GameCommand::CancelOffer { sells } => Order::CancelOffer(self.picked(given, sells)?.id),
            GameCommand::MakeOffer => {
                let ((id, tier), amount) = (given.chosen?, amount(2).filter(|amount| *amount > 0)?);
                let is_anonymous = stage.is_true("market-choice.anonymous");
                let price = Some(given.price).filter(|price| *price > 0)?;
                Order::MakeOffer { sells: given.is_selling, id, tier, amount, price, is_anonymous }
            }
            _ => return None,
        })
    }

    fn picked(&self, given: &Given, sells: bool) -> Option<&Offer> {
        let key = given.picked.get(usize::from(sells))?;
        self.sides.of(sells).iter().find(|offer| key_of(offer.id) == *key)
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, state: &State, files: &Appearances, stage: &mut Stage) -> Option<Order> {
        // The player closed it.
        if self.is_open && !stage.interface.is_open(WINDOW) {
            self.close(stage);
            return Some(Order::LeaveMarket);
        }
        let Some(goods) = self.goods.take() else {
            if self.is_open {
                self.close(stage);
            }
            return None;
        };
        if !self.is_open {
            self.catalogue.begin(stage);
            for (name, value) in [("page", "offers"), ("side", "sell")] {
                stage.change(&format!("{CHOICE}.{name}"), value.into());
            }
            stage.open_window(WINDOW);
            self.is_open = true;
        }
        if let Some((id, tier)) = self.asked.take() {
            stage.change(&format!("{CHOICE}.chosen"), format!("{id}:{tier}").into());
        }
        self.catalogue.show(std::mem::take(&mut self.are_goods_new), &goods, state, files, stage);
        let asked = self.show(&goods, state, files, stage);
        self.goods = Some(goods);
        asked
    }

    fn show(&mut self, goods: &Stock, state: &State, files: &Appearances, stage: &mut Stage) -> Option<Order> {
        let given = self.read(state, files, stage);
        let before = self.given.replace(given.clone());
        let is_other = before.as_ref().is_none_or(|before| before.chosen != given.chosen);
        let is_page = before.as_ref().is_some_and(|before| before.page != given.page);
        let asked = self.ask(&given, is_other, is_page);
        if asked.is_some() {
            // What is seen belongs to something else.
            let was_list = before.as_ref().is_some_and(|before| matches!(before.page.as_str(), "own" | "history"));
            if is_other || was_list || given.page != "offers" {
                (self.sides, self.is_new) = (Sides::default(), true);
            }
            if is_other {
                self.details = None;
            }
        }
        if !std::mem::take(&mut self.is_new) && before.as_ref() == Some(&given) {
            return asked;
        }
        let is_side = before.as_ref().is_some_and(|before| before.is_selling != given.is_selling);
        if is_other || is_side {
            stage.change("market-choice.price", "".into());
            stage.change("market-choice.amount", 0_u32.into());
        }
        let given = self.read(state, files, stage);
        self.count(goods, &given, state, files, stage);
        self.given = Some(self.read(state, files, stage));
        asked
    }

    fn ask(&self, given: &Given, is_other: bool, is_page: bool) -> Option<Order> {
        match given.page.as_str() {
            "own" => is_page.then_some(Order::SeeOffers(OfferPage::Own, false)),
            "history" => is_page.then_some(Order::SeeOffers(OfferPage::History, false)),
            page => {
                let (id, tier) = given.chosen?;
                let page_of = OfferPage::Of { id, tier: tier.unwrap_or_default() };
                (is_other || (is_page && page == "offers")).then_some(Order::SeeOffers(page_of, tier.is_some()))
            }
        }
    }

    fn read(&self, state: &State, files: &Appearances, stage: &Stage) -> Given {
        let text = |name: &str| stage.text(&format!("{CHOICE}.{name}"));
        let amount = |name: &str| text(name).parse::<f64>().map_or(0, |amount| amount as u32);
        Given {
            chosen: self.catalogue.chosen(files, stage),
            page: text("page"),
            picked: [text("buy"), text("sell")],
            money: state.resource(BANK).saturating_add(state.resource(CASH)),
            coins: state.transferable_coins(),
            is_selling: text("side") == "sell",
            price: text("price").parse().unwrap_or_default(),
            amounts: [amount("buy-amount"), amount("sell-amount"), amount("amount")],
            language: stage.interface.language().to_owned(),
        }
    }

    /// Writes all that the window shows.
    fn count(&self, goods: &Stock, given: &Given, state: &State, files: &Appearances, stage: &mut Stage) {
        let (id, tier) = given.chosen.unwrap_or_default();
        let has = goods.get(&(id, tier.unwrap_or_default())).copied().unwrap_or_default();
        let step = packet(id);
        let own_name = state
            .greeting()
            .and_then(|greeting| state.creatures().get(greeting.player))
            .map_or("", |own| own.name.as_str());
        // How many of an offer the character could accept.
        // ASSUMED(15.40): nothing of an own offer.
        let most_of = |offer: &Offer, sells: bool| -> u32 {
            let most = if sells {
                u32::try_from(given.money / offer.price.max(1)).unwrap_or(u32::MAX).min(offer.amount.into())
            } else {
                offer.amount.min(has).into()
            };
            if given.chosen.is_none() || offer.by == own_name { 0 } else { packed(most, step) }
        };
        for (place, (name, sells)) in [("buy", false), ("sell", true)].into_iter().enumerate() {
            let offers = self.sides.of(sells);
            let is_past = given.page == "history";
            let rows = offers.iter().take(MOST_SHOWN).map(|offer| {
                let most = if given.page == "offers" { most_of(offer, sells) } else { 1 };
                row(offer, sells, most > 0, is_past, files, stage)
            });
            let rows = Value::List(rows.collect());
            let picked = self.picked(given, sells);
            let most = picked.map_or(0, |offer| most_of(offer, sells));
            let amount = fitted(given.amounts.get(place).copied().unwrap_or_default(), most, step);
            let total = picked.map_or(0, |offer| offer.price.saturating_mul(amount.into()));
            let side = Value::map([
                ("offers", rows),
                ("number", (offers.len() as u32).into()),
                ("hidden", more(offers.len().saturating_sub(MOST_SHOWN))),
                ("least", step.min(most).into()),
                ("most", most.into()),
                ("amount", amount.into()),
                ("total", Value::Number(total as f64)),
                ("is-chosen", picked.is_some().into()),
                ("is-ready", (amount > 0).into()),
            ]);
            stage.change(&format!("{DATA}.{name}"), side);
            stage.change(&format!("{CHOICE}.{name}-amount"), amount.into());
        }

        let is_piled = files.object(id).is_some_and(|object| object.flags.has(Flags::COUNTED));
        let most = if given.chosen.is_some() {
            packed(most_to_make(given.is_selling, given.price, given.money, has.into(), is_piled), step)
        } else {
            0
        };
        let amount = fitted(given.amounts.get(2).copied().unwrap_or_default(), most, step);
        let worth = given.price.saturating_mul(amount.into()).min(HIGHEST_TOTAL);
        let cost = if amount > 0 { fee(worth) } else { 0 };
        let total = if given.is_selling { worth as f64 - cost as f64 } else { worth as f64 + cost as f64 };
        // ASSUMED(15.40): the client only counts how many offers there are, and the server says the rest.
        let may_make = amount > 0 && given.price > 0 && self.own < MOST_OWN;
        let offer = Value::map([
            ("least", step.min(most).into()),
            ("most", most.into()),
            ("amount", amount.into()),
            ("worth", Value::Number(worth as f64)),
            ("fee", Value::Number(cost as f64)),
            ("total", Value::Number(total)),
            ("is-ready", may_make.into()),
        ]);
        stage.change("market.making", offer);
        stage.change("market-choice.amount", amount.into());
        stage.change("market.money", Value::Number(given.money as f64));
        stage.change("market.cash", Value::Number(state.resource(CASH) as f64));
        stage.change("market.bank", Value::Number(state.resource(BANK) as f64));
        stage.change("market.coins", state.transferable_coins().into());
        stage.change("market.all-coins", state.coins().into());
        stage.change("market.is-listing", matches!(given.page.as_str(), "offers" | "details").into());
        let chosen = given.chosen.map(|(id, tier)| crate::stash::thing(id, tier.unwrap_or_default(), has.into()));
        stage.change("market.chosen", chosen.unwrap_or_default());
        let about = self.details.as_ref().filter(|details| {
            given.chosen.is_some_and(|(id, tier)| (details.id, details.tier) == (id, tier.unwrap_or_default()))
        });
        stage.change("market.about", about.map_or_else(String::new, |details| about_of(details, stage)).into());
        stage.change("market.days", about.map_or_else(String::new, |details| days_of(details, stage)).into());
    }
}

fn more(number: usize) -> Value {
    if number > 0 { (number as u32).into() } else { Value::Nil }
}

/// At least one packet, when there is any.
fn fitted(amount: u32, most: u32, step: u32) -> u32 {
    packed(amount, step).clamp(step.min(most), most)
}

fn key_of(id: OfferId) -> String {
    format!("{}:{}", id.time, id.number)
}

fn row(offer: &Offer, sells: bool, is_possible: bool, is_past: bool, files: &Appearances, stage: &Stage) -> Value {
    let name = files.name(offer.item);
    let tier = offer.tier.to_string();
    let is_plain = offer.tier == 0 || !has_tier(offer.item, files);
    let name = if is_plain {
        name.to_owned()
    } else {
        stage.interface.translate("market.with-tier", &[("name", name.into()), ("tier", tier.as_str().into())])
    };
    let end = match offer.end {
        OfferEnd::Active => "active",
        OfferEnd::Cancelled => "cancelled",
        OfferEnd::Expired => "expired",
        OfferEnd::Accepted if sells => "sold",
        OfferEnd::Accepted => "bought",
    };
    Value::map([
        ("key", key_of(offer.id).into()),
        ("by", offer.by.as_str().into()),
        ("name", name.into()),
        ("amount", u32::from(offer.amount).into()),
        ("price", Value::Number(offer.price as f64)),
        ("total", Value::Number(offer.price.saturating_mul(offer.amount.into()) as f64)),
        ("time", time_of(offer.id.time).into()),
        ("end", if is_past { end.into() } else { Value::Nil }),
        ("is-possible", is_possible.into()),
    ])
}

/// In the clock of this computer.
// ASSUMED(15.40): how the day is written.
fn time_of(seconds: u32) -> String {
    let at = Timestamp::from_second(seconds.into()).unwrap_or_default();
    at.to_zoned(TimeZone::system()).strftime("%Y-%m-%d, %H:%M:%S").to_string()
}

fn about_of(details: &MarketDetails, stage: &Stage) -> String {
    let lines = TEXTS.iter().zip(&details.texts).filter(|(_, text)| !text.is_empty());
    let line = |(name, text): (&&str, &String)| {
        stage.interface.translate(&format!("market.texts.{name}"), &[("text", text.as_str().into())])
    };
    lines.map(line).collect::<Vec<_>>().join("\n")
}

/// What was dealt in the days that the server told about.
fn days_of(details: &MarketDetails, stage: &Stage) -> String {
    let side = |title: &str, days: &[MarketDay]| {
        let deals: u64 = days.iter().map(|day| u64::from(day.deals)).sum();
        let total = days.iter().fold(0_u64, |sum, day| sum.saturating_add(day.total));
        let highest = days.iter().map(|day| day.highest).max().unwrap_or_default();
        let lowest = days.iter().map(|day| day.lowest).min().unwrap_or_default();
        let average = total.checked_div(deals).unwrap_or_default();
        let line = |(name, number): (&str, u64)| {
            let text = stage.interface.number(number as f64);
            format!(
                "  {}",
                stage.interface.translate(&format!("market.days.{name}"), &[("text", text.as_str().into())])
            )
        };
        let lines = [("deals", deals), ("highest", highest), ("average", average), ("lowest", lowest)].map(line);
        format!("{}\n{}", stage.interface.translate(&format!("market.{title}"), &[]), lines.join("\n"))
    };
    format!("{}\n\n{}", side("buy-offers", &details.bought), side("sell-offers", &details.sold))
}

#[cfg(test)]
mod tests;
