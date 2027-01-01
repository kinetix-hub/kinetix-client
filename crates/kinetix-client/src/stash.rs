// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The stash, where things are only counted. The server says what is in it, and opens its window.

use std::cmp::Reverse;

use kinetix_assets::Appearances;
use kinetix_ui::Value;
use toml::{Table, Value as Kind};

use crate::analysers::Prices;
use crate::layouts::Layouts;
use crate::stage::Stage;
use crate::wares::{self, Filter};

const WINDOW: &str = "stash";
const DATA: &str = "stash";
const SEARCH: &str = "stash-search";
const PART: &str = "stash";
/// What the player chose, which stays for the next time.
const CHOICES: &str = "layout.stash";
/// In the order of the official client, each one with the other way after it.
const ORDERS: [&str; 12] = [
    "name",
    "name-backwards",
    "market",
    "market-backwards",
    "total-market",
    "total-market-backwards",
    "npc",
    "npc-backwards",
    "total-npc",
    "total-npc-backwards",
    "amount",
    "amount-backwards",
];
/// Things that are seen at once. The search finds the others.
const MOST_SHOWN: usize = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Given {
    filter: Filter,
    order: String,
    language: String,
}

#[derive(Default)]
pub struct Stash {
    things: Vec<(u16, u32)>,
    is_told: bool,
    given: Option<Given>,
    kept: Option<Kind>,
}

struct Row<'a> {
    id: u16,
    amount: u32,
    name: &'a str,
    npc: u64,
    market: u64,
}

impl Stash {
    pub fn hear(&mut self, things: &[(u16, u32)]) {
        (self.things, self.is_told) = (things.to_vec(), true);
    }

    /// Reads what this character chose.
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.kept = layouts.read(PART);
        let order = self.kept.as_ref().and_then(|kept| kept.get("order")?.as_str());
        let order = order.filter(|order| ORDERS.contains(order)).unwrap_or("name").to_owned();
        stage.change(CHOICES, Value::map([("order", order.into()), ("kind", wares::ALL.into()), ("buyer", "".into())]));
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        for path in [DATA, SEARCH, CHOICES] {
            stage.change(path, Value::Nil);
        }
        *self = Self::default();
    }

    pub fn amount(&self, id: u16) -> u32 {
        self.things.iter().find(|(own, _)| *own == id).map_or(0, |(_, amount)| *amount)
    }

    pub fn update(&mut self, files: &Appearances, prices: &Prices, stage: &mut Stage, layouts: &Layouts) {
        let is_told = std::mem::take(&mut self.is_told);
        if !stage.interface.is_open(WINDOW) {
            if !is_told {
                if self.given.take().is_some() {
                    stage.change(DATA, Value::Nil);
                }
                return;
            }
            stage.change(SEARCH, "".into());
            stage.open_window(WINDOW);
        }
        let given = Given {
            filter: Filter {
                kind: stage.text("layout.stash.kind"),
                search: stage.text(SEARCH).trim().to_lowercase(),
                buyer: stage.text("layout.stash.buyer"),
                ..Filter::default()
            },
            order: stage.text("layout.stash.order"),
            language: stage.interface.language().to_owned(),
        };
        if self.given.as_ref().is_none_or(|before| before.language != given.language) {
            stage.change("stash.orders", wares::listed(ORDERS));
            stage.change("stash.kinds", wares::listed([wares::ALL].into_iter().chain(wares::kinds(stage))));
            stage.change("stash.buyers", wares::buyers(files));
        }
        if !is_told && self.given.as_ref() == Some(&given) {
            return;
        }
        self.show(&given, files, prices, stage);
        if self.given.as_ref().is_some_and(|before| before.order != given.order) {
            let kept = Kind::Table(Table::from_iter([("order".to_owned(), Kind::String(given.order.clone()))]));
            layouts.keep(PART, Some(kept.clone()));
            self.kept = Some(kept);
        }
        self.given = Some(given);
    }

    fn show(&self, given: &Given, files: &Appearances, prices: &Prices, stage: &mut Stage) {
        let seen = self.things.iter().filter(|(id, amount)| *amount > 0 && given.filter.allows(*id, files));
        let mut rows: Vec<_> = seen
            .map(|&(id, amount)| Row {
                id,
                amount,
                name: files.name(id),
                npc: files.trade(id).pays.into(),
                market: prices.in_market(id),
            })
            .collect();
        sort(&mut rows, &given.order);
        let hidden = rows.len().saturating_sub(MOST_SHOWN);
        rows.truncate(MOST_SHOWN);
        let written = |name: &str, place: &str, amount: u64| {
            stage.interface.translate(&format!("stash.{name}"), &[(place, Value::Number(amount as f64))])
        };
        let things = rows.into_iter().map(|row| {
            let (npc, market) = (row.npc as f64, row.market as f64);
            let mut about =
                vec![stage.interface.translate(
                    "stash.about",
                    &[("amount", Value::Number(row.amount.into())), ("name", row.name.into())],
                )];
            if row.npc > 0 {
                about.push(written("npc-value", "price", row.npc));
            }
            if files.trade(row.id).market.is_some() {
                about.push(written("market-value", "price", row.market));
            }
            Value::map([
                ("number", u32::from(row.id).into()),
                ("name", row.name.into()),
                ("units", row.amount.into()),
                ("thing", thing(row.id, 0, row.amount)),
                ("about", about.join("\n").into()),
                ("npc", Value::Number(npc)),
                ("market", Value::Number(market)),
            ])
        });
        stage.change("stash.things", Value::List(things.collect()));
        stage.change("stash.hidden", if hidden > 0 { (hidden as u32).into() } else { Value::Nil });
    }
}

/// As the place of a thing shows it.
pub fn thing(id: u16, tier: u8, amount: u32) -> Value {
    Value::map([
        ("id", u32::from(id).into()),
        ("amount", amount.clamp(1, 100).into()),
        ("count", wares::short(amount).into()),
        ("tier", if tier > 0 { u32::from(tier).into() } else { Value::Nil }),
    ])
}

/// The names of the official orders begin with the first one of each pair.
fn sort(rows: &mut [Row<'_>], order: &str) {
    let (order, is_backwards) = order.strip_suffix("-backwards").map_or((order, false), |order| (order, true));
    rows.sort_by_cached_key(|row| (row.name.to_lowercase(), row.id));
    let worth = |row: &Row<'_>| match order {
        "market" => row.market,
        "total-market" => row.market.saturating_mul(row.amount.into()),
        "npc" => row.npc,
        "total-npc" => row.npc.saturating_mul(row.amount.into()),
        "amount" => row.amount.into(),
        _ => 0,
    };
    match (order, is_backwards) {
        ("name", true) => rows.reverse(),
        ("name", false) => {}
        // The most valuable is the first.
        (_, false) => rows.sort_by_key(|row| Reverse(worth(row))),
        (_, true) => rows.sort_by_key(worth),
    }
}

#[cfg(test)]
mod tests;
