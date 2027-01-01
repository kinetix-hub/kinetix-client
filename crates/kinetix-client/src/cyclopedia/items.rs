// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The page of the items: what the server tells of each one, who buys and sells it, and what its loot is worth.

use std::rc::Rc;

use kinetix_assets::Appearances;
use kinetix_protocol::{Order, Seen};
use kinetix_ui::Value;

use super::{number, put, taken};
use crate::game::Game;
use crate::inspect::trains;
use crate::layouts::Layouts;
use crate::prices::{MOST_PRICE, Prices};
use crate::stage::Stage;
use crate::wares::{Catalogue, Stock, kind_of};

const DATA: &str = "cyclopedia.items";
const CHOICE: &str = "cyclopedia-choice.items";
/// More than any thing has.
const MOST_LINES: usize = 200;

/// What the page was last made of.
#[derive(PartialEq)]
struct Given {
    prices: u32,
    has_premium: bool,
    language: String,
}

pub struct Items {
    catalogue: Catalogue,
    has_begun: bool,
    shown: Option<u16>,
    /// What the server said of it, which takes a while.
    told: Option<String>,
    given: Option<Given>,
}

impl Default for Items {
    fn default() -> Self {
        let catalogue = Catalogue::of_everything(DATA, CHOICE);
        Self { catalogue, has_begun: false, shown: None, told: None, given: None }
    }
}

fn path(name: &str) -> String {
    format!("{CHOICE}.{name}")
}

impl Items {
    pub fn hear(&mut self, things: &[Seen]) {
        let Some(seen) = things.iter().find(|seen| Some(seen.item.id) == self.shown) else { return };
        let lines = seen.about.iter().take(MOST_LINES).map(|(name, value)| format!("{name}: {value}"));
        self.told = Some(lines.collect::<Vec<_>>().join("\n"));
        self.given = None;
    }

    fn begin(&mut self, stage: &mut Stage) {
        if !std::mem::replace(&mut self.has_begun, true) {
            stage.change(DATA, Value::Nil);
            self.catalogue.begin(stage);
        }
    }

    /// Chooses a thing in the list, as if the player had looked for it.
    pub fn look_at(&mut self, item: u16, files: &Appearances, stage: &mut Stage) {
        self.begin(stage);
        let item = stage.prices.page_of(item);
        stage.change(&path("search"), "".into());
        stage.change(&path("kind"), kind_of(item, files).into());
        stage.change(&path("chosen"), format!("{item}:0").into());
    }

    /// While the page is in sight. Returns what to ask the server for.
    pub fn update(&mut self, game: &Game, stage: &mut Stage, layouts: &Layouts) -> Option<Order> {
        let files = &game.appearances;
        self.begin(stage);
        self.catalogue.show(false, &Stock::new(), &game.state, files, stage);
        let has_premium = game.state.standing().has_premium;
        let chosen = self.catalogue.chosen(files, stage).map(|(item, _)| item);
        let is_new = self.shown != chosen;
        if is_new {
            (self.shown, self.told, self.given) = (chosen, None, None);
            put(stage, &format!("{DATA}.number"), chosen.map(number).unwrap_or_default());
            if let Some(item) = chosen {
                let (own, by_market) = (stage.prices.own(item), stage.prices.is_by_market(item));
                stage.change(&path("own"), written(own).into());
                stage.change(&path("source"), if by_market { "market" } else { "npc" }.into());
            }
        } else if let Some(item) = chosen {
            follow(item, has_premium, stage, layouts);
        }
        let item = chosen?;
        let language = stage.interface.language().to_owned();
        let given = Given { prices: stage.prices.changes, has_premium, language };
        if self.given.as_ref() != Some(&given) {
            let page = page(item, self.told.as_deref(), has_premium, trains(item, files), &stage.prices.clone());
            put(stage, &format!("{DATA}.page"), page);
            self.given = Some(given);
        }
        is_new.then_some(Order::LookCloser(item))
    }
}

/// Does what was chosen in the page.
fn follow(item: u16, has_premium: bool, stage: &mut Stage, layouts: &Layouts) {
    let by_market = stage.text(&path("source")) == "market";
    if by_market != stage.prices.is_by_market(item) {
        Rc::make_mut(&mut stage.prices).choose_market(item, by_market, layouts);
    }
    let text = stage.text(&path("own"));
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    if digits != text {
        stage.change(&path("own"), digits.as_str().into());
    }
    let own = digits.parse().unwrap_or(if digits.is_empty() { 0 } else { MOST_PRICE }).min(MOST_PRICE);
    if has_premium && own != stage.prices.own(item) {
        Rc::make_mut(&mut stage.prices).choose(item, own, layouts);
    }
}

fn written(own: u32) -> String {
    if own == 0 { String::new() } else { own.to_string() }
}

fn page(item: u16, told: Option<&str>, has_premium: bool, trains: Value, prices: &Prices) -> Value {
    let amount = |amount: u64| Value::Number(amount as f64);
    let deals = |buys: bool| {
        let rows = prices.files.deals(item, buys).map(|deal| {
            Value::map([("name", deal.name.into()), ("place", deal.place.into()), ("price", deal.price.into())])
        });
        Value::List(rows.collect())
    };
    Value::map([
        ("about", told.map(Value::from).unwrap_or_default()),
        ("buyers", deals(true)),
        ("sellers", deals(false)),
        ("market", amount(prices.in_market(item))),
        ("worth", amount(prices.of_loot(item))),
        ("grade", (prices.grade(item) as u32).into()),
        ("has-premium", has_premium.into()),
        ("trains", trains),
    ])
}

/// What was asked for in another page or window.
pub fn wanted(stage: &mut Stage) -> Option<u16> {
    taken(stage, "item").filter(|item| *item > 0)
}

/// Where the lists of the quick loot say whether the thing is in them.
pub const LISTED: [&str; 2] = ["cyclopedia.items.number", "cyclopedia-choice.items.is-listed"];
pub const LIST_IS_FULL: &str = "cyclopedia.items.is-list-full";
