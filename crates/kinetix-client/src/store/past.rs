// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the account paid and received in the store, and the coins of the market.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use kinetix_protocol::{StoreDeal, StoreLine, StorePart};
use kinetix_ui::Value;

use crate::stage::Stage;

const GIFT: u8 = 1;
const REFUND: u8 = 2;
/// The coins of each line, by their numbers.
const COINS: [&str; 4] = ["tibia-coin", "transferable", "tournament", "cosmetic-token"];

pub struct Past {
    /// Counted from 0.
    pub page: u32,
    pub pages: u32,
    pub lines: Vec<StoreLine>,
}

/// In the clock of this computer.
// ASSUMED(15.40): how the day is written, as in the market.
fn time_of(seconds: u32) -> Value {
    let at = Timestamp::from_second(seconds.into()).unwrap_or_default();
    at.to_zoned(TimeZone::system()).strftime("%Y-%m-%d, %H:%M:%S").to_string().into()
}

/// With its sign, also when it is a gain.
fn signed(number: i64, stage: &Stage) -> String {
    let text = stage.interface.number(number as f64);
    if number > 0 { format!("+{text}") } else { text }
}

impl Past {
    pub fn shown(&self, stage: &Stage) -> Value {
        let rows = self.lines.iter().map(|line| row(line, stage)).collect();
        let pages = self.pages.max(1);
        Value::map([
            ("rows", Value::List(rows)),
            ("page", self.page.into()),
            ("read", self.page.saturating_add(1).min(pages).into()),
            ("pages", pages.into()),
            ("back", if self.page > 0 { (self.page - 1).into() } else { Value::Nil }),
            ("next", if self.page + 1 < pages { (self.page + 1).into() } else { Value::Nil }),
        ])
    }
}

fn row(line: &StoreLine, stage: &Stage) -> Value {
    let told = |name: &str| (stage.interface.translate(&format!("store.past.{name}"), &[]), "given", Value::Nil);
    let coin = COINS.get(usize::from(line.currency)).copied().unwrap_or("tibia-coin");
    let (amount, sign, coin) = match (line.mode, line.amount) {
        (GIFT, _) => told("gift"),
        (REFUND, _) => told("refund"),
        (_, 0) => (told("free").0, "gain", Value::Nil),
        (_, amount) => (signed(amount.into(), stage), if amount < 0 { "loss" } else { "gain" }, coin.into()),
    };
    Value::map([
        ("number", line.number.into()),
        ("time", time_of(line.time)),
        ("amount", amount.into()),
        ("sign", sign.into()),
        ("coin", coin),
        ("text", stage.interface.server_text(&line.text).into()),
        ("has-details", line.has_details.into()),
    ])
}

/// More about coins that were sold or bought in the market: what it was, and every time that somebody took a part.
pub fn deal(deal: &StoreDeal, stage: &Stage) -> Value {
    let fact = |name: &str, value: Value, coin: &str| {
        Value::map([("name", name.into()), ("value", value), ("coin", coin.into())])
    };
    let number = |number: f64| stage.interface.number(number).into();
    let (facts, parts) = match deal {
        StoreDeal::Single { time, text, character, coins, price, gold } => (
            vec![
                fact("time", time_of(*time), ""),
                fact("what", stage.interface.server_text(text).into(), ""),
                fact("character", character.as_str().into(), ""),
                fact(if *gold < 0 { "bought" } else { "sold" }, signed((*coins).into(), stage).into(), "transferable"),
                fact("price", number(*price as f64), "gold"),
                fact(if *gold > 0 { "received" } else { "spent" }, signed(*gold, stage).into(), "gold"),
            ],
            Value::Nil,
        ),
        StoreDeal::InParts { character, coins, sold, standing, price, gold, parts } => {
            let row = |part: &StorePart| {
                Value::map([
                    ("time", time_of(part.time)),
                    ("text", stage.interface.server_text(&part.text).into()),
                    ("amount", signed(part.amount, stage).into()),
                    ("sign", if part.amount < 0 { "loss" } else { "gain" }.into()),
                    ("coin", if part.is_gold { "gold" } else { "transferable" }.into()),
                ])
            };
            let facts = vec![
                fact("character", character.as_str().into(), ""),
                fact("offer", number((*coins).into()), "transferable"),
                fact("price", number(*price as f64), "gold"),
                fact("received", number(*gold as f64), "gold"),
                fact("sold", number((*sold).into()), "transferable"),
                fact("standing", number((*standing).into()), "transferable"),
            ];
            (facts, Value::List(parts.iter().map(row).collect()))
        }
    };
    Value::map([("facts", Value::List(facts)), ("parts", parts)])
}
