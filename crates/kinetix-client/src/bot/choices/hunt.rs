// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_bot::Hunt;
use kinetix_ui::Value;

use super::{Given, Rows, supplies};

const HUNT: &str = "hunt";
/// What is done with the monsters on the way.
pub const MONSTERS: [&str; 2] = ["fight", "pass"];
/// As many as the screen can have around the character.
const MOST_MONSTERS: f64 = 10.0;

pub fn first() -> Hunt {
    Hunt {
        is_on: false,
        fights: true,
        monsters: 1,
        loots: true,
        repeats: true,
        crosses: false,
        supplies: supplies::first(),
    }
}

pub fn rows(hunt: &Hunt, route: &str) -> Rows {
    let [fight, pass] = MONSTERS;
    let row = [
        ("on", hunt.is_on.into()),
        ("route", route.into()),
        ("does", if hunt.fights { fight } else { pass }.into()),
        ("monsters", hunt.monsters.into()),
        ("loots", hunt.loots.into()),
        ("repeats", hunt.repeats.into()),
        ("crosses", hunt.crosses.into()),
    ];
    vec![(HUNT, Value::map(row))]
}

/// With the name of the route.
pub fn read(given: Given<'_>) -> (Hunt, String) {
    let first = first();
    let is = |name: &str, first: bool| match given.of(HUNT, name) {
        Value::Bool(is) => is,
        _ => first,
    };
    let hunt = Hunt {
        is_on: is("on", first.is_on),
        fights: given.word(HUNT, "does") != MONSTERS[1],
        monsters: given.number(HUNT, "monsters", 1.0, MOST_MONSTERS).map_or(first.monsters, |least| least as u32),
        loots: is("loots", first.loots),
        repeats: is("repeats", first.repeats),
        crosses: is("crosses", first.crosses),
        supplies: supplies::read(given),
    };
    (hunt, given.word(HUNT, "route"))
}
