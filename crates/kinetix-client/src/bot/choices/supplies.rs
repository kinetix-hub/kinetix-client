// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_bot::{MOST_SUPPLIES, Supplies, Supply};
use kinetix_ui::Value;

use super::{Given, Rows, choice};

pub const SUPPLIES: [&str; MOST_SUPPLIES] = ["supply-1", "supply-2", "supply-3", "supply-4", "supply-5"];
const CAPACITY: &str = "capacity";
/// Of each one. The server sells no more at once.
pub const MOST: u32 = 10_000;
const MOST_CAPACITY: u32 = 50_000;

pub fn first() -> Supplies {
    let row = Supply { item: None, least: 20, most: 100 };
    Supplies { rows: [row; MOST_SUPPLIES], minds_capacity: false, capacity: 100 }
}

pub fn rows(supplies: &Supplies) -> Rows {
    let row = |row: &Supply| Value::map([choice(row.item), ("least", row.least.into()), ("most", row.most.into())]);
    let mut rows: Rows = SUPPLIES.into_iter().zip(&supplies.rows).map(|(name, own)| (name, row(own))).collect();
    let capacity = [("on", supplies.minds_capacity.into()), ("below", supplies.capacity.into())];
    rows.push((CAPACITY, Value::map(capacity)));
    rows
}

pub fn read(given: Given<'_>) -> Supplies {
    let first = first();
    let number = |row: &str, name: &str, most: u32, other: u32| {
        given.number(row, name, 1.0, most.into()).map_or(other, |number| number as u32)
    };
    let mut rows = first.rows;
    for (name, row) in SUPPLIES.into_iter().zip(&mut rows) {
        let (least, most) = (number(name, "least", MOST, row.least), number(name, "most", MOST, row.most));
        *row = Supply { item: given.choice(name), least, most };
    }
    let capacity = number(CAPACITY, "below", MOST_CAPACITY, first.capacity);
    Supplies { rows, minds_capacity: given.is_on(CAPACITY, "on"), capacity }
}
