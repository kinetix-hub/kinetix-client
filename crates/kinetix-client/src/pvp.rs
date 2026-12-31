// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What fights between players cost: the window of the kills that were not justified, and the blessings.

use jiff::Timestamp;
use jiff::tz::TimeZone;
use kinetix_protocol::{Blessed, BlessedLevel, BlessingEvent, Blessings, Message, Unjust, Unjustified};
use kinetix_state::State;
use kinetix_ui::Value;

use crate::stage::Stage;

pub const UNJUST: &str = "unjust-points";
const WINDOW: &str = "blessings";
const DATA: &str = "pvp";
/// The skulls that stay for days.
const RED: u8 = 4;
const BLACK: u8 = 5;
/// The three times that the server counts, in its order.
const TIMES: [&str; 3] = ["day", "week", "month"];
/// Pixels of a bar that is full, and with the edges, from which the official client counts.
const BAR: u32 = 69;
const WHOLE_BAR: u32 = 71;

struct Kind {
    bit: u16,
    name: &'static str,
    /// Its place in the image with all of them.
    icon: u32,
}

/// The one that new characters have. It has no place in the window.
const ADVENTURER: Kind = Kind { bit: 1, name: "adventurer", icon: 0 };
const KINDS: [Kind; 9] = [
    ADVENTURER,
    Kind { bit: 2, name: "twist-of-fate", icon: 8 },
    Kind { bit: 4, name: "wisdom-of-solitude", icon: 3 },
    Kind { bit: 8, name: "spark-of-the-phoenix", icon: 5 },
    Kind { bit: 16, name: "fire-of-the-suns", icon: 2 },
    Kind { bit: 32, name: "spiritual-shielding", icon: 4 },
    Kind { bit: 64, name: "embrace-of-tibia", icon: 1 },
    Kind { bit: 128, name: "heart-of-the-mountain", icon: 6 },
    Kind { bit: 256, name: "blood-of-the-mountain", icon: 7 },
];

/// What the side window and the button of the inventory show.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Given {
    unjust: Unjust,
    open_fights: u8,
    skull: u8,
    blessed: Blessed,
    language: String,
}

#[derive(Default)]
pub struct Pvp {
    given: Option<Given>,
    heard: Option<Box<Blessings>>,
}

impl Pvp {
    pub fn hear(&mut self, message: &Message) {
        if let Message::Blessings(blessings) = message {
            self.heard = Some(blessings.clone());
        }
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        stage.change(WINDOW, Value::Nil);
        stage.change(DATA, Value::Nil);
        *self = Self::default();
    }

    pub fn update(&mut self, state: &State, stage: &mut Stage) {
        let own = state.greeting().and_then(|greeting| state.creatures().get(greeting.player));
        let given = Given {
            unjust: *state.unjust(),
            open_fights: state.open_fights(),
            skull: own.map_or(0, |own| own.skull),
            blessed: state.blessed(),
            language: stage.interface.language().to_owned(),
        };
        if self.given.as_ref() != Some(&given) {
            let value = shown(&given, stage);
            stage.change(DATA, value);
            self.given = Some(given);
        }
        if let Some(blessings) = self.heard.take() {
            stage.change(WINDOW, described(&blessings, state.standing().has_premium));
            if !stage.interface.is_open(WINDOW) {
                stage.open_window(WINDOW);
            }
        }
    }
}

fn shown(given: &Given, stage: &Stage) -> Value {
    let (current, next) = match given.skull {
        RED => ("red".into(), "black"),
        BLACK => ("black".into(), "black"),
        _ => (Value::Nil, "red"),
    };
    let time = |(name, time): (&str, &Unjustified)| {
        let color = match time.left {
            0 | 1 => "red",
            2 => "yellow",
            _ => "green",
        };
        let filled = (u32::from(time.progress) * WHOLE_BAR / 100).min(BAR);
        Value::map([
            ("name", name.into()),
            ("filled", filled.into()),
            ("color", color.into()),
            ("left", u32::from(time.left).into()),
        ])
    };
    let marks = given.blessed.marks;
    let names = KINDS.iter().filter(|kind| marks & kind.bit != 0);
    let names = names.map(|kind| stage.interface.translate(&format!("blessings.names.{}", kind.name), &[]));
    let names = names.collect::<Vec<_>>().join("\n");
    let names = match names.as_str() {
        "" => Value::Nil,
        names => stage.interface.translate("inventory.blessings", &[("names", names.into())]).into(),
    };
    let level = match given.blessed.level {
        BlessedLevel::Grey => "grey",
        BlessedLevel::Gold => "gold",
        BlessedLevel::Green => "green",
    };
    let days = Some(given.unjust.skull_days).filter(|days| *days > 0);
    Value::map([
        ("open", u32::from(given.open_fights).into()),
        ("skull", current),
        ("next", next.into()),
        ("days", days.map_or(Value::Nil, |days| u32::from(days).into())),
        ("times", Value::List(TIMES.into_iter().zip(&given.unjust.times).map(time).collect())),
        ("blessed", level.into()),
        ("blessings", names),
        ("adventurer", (marks & ADVENTURER.bit != 0).into()),
    ])
}

/// What the window with everything about the blessings shows.
fn described(blessings: &Blessings, has_premium: bool) -> Value {
    let charges = |bit: u16| blessings.all.iter().find(|blessing| blessing.id == bit);
    let all = blessings.all.iter().filter_map(|blessing| {
        let kind = KINDS.iter().find(|kind| kind.bit == blessing.id && kind.bit != ADVENTURER.bit)?;
        Some(Value::map([
            ("name", kind.name.into()),
            ("icon", kind.icon.into()),
            ("charges", u32::from(blessing.charges).into()),
            ("from-store", u32::from(blessing.from_store).into()),
            ("missing", (blessing.charges == 0).into()),
        ]))
    });
    let mut costs = Vec::new();
    let mut add = |kind: &str, first: f32, second: f32| {
        costs.push(Value::map([
            ("kind", kind.into()),
            ("first", Value::Number(tenths(first))),
            ("second", Value::Number(tenths(second))),
        ]));
    };
    let (least, most) = blessings.saved_from_players;
    add(if least == most { "players" } else { "players-range" }, least.into(), most.into());
    add("monsters", blessings.saved_from_monsters.into(), 0.0);
    let (players, monsters) = (blessings.against_players, blessings.against_monsters);
    for (same, each, first, second) in [
        ("container", "container-each", players.container, monsters.container),
        ("items", "items-each", players.items, monsters.items),
    ] {
        add(if first == second { same } else { each }, first, second);
    }
    if charges(ADVENTURER.bit).is_some_and(|blessing| blessing.charges > 0) {
        add("adventurer", 0.0, 0.0);
    }
    if blessings.has_amulet {
        add(if blessings.has_skull { "amulet-off" } else { "amulet" }, 0.0, 0.0);
    }
    if blessings.has_skull {
        add("skull", 0.0, 0.0);
    }
    let status = match (has_premium, blessings.is_promoted) {
        (true, true) => "has-both",
        (true, false) => "lacks-promotion",
        (false, true) => "lacks-premium",
        (false, false) => "lacks-both",
    };
    Value::map([
        ("all", Value::List(all.collect())),
        ("premium", has_premium.into()),
        ("status", status.into()),
        ("promotion", u32::from(blessings.promotion).into()),
        ("costs", Value::List(costs)),
        ("past", Value::List(blessings.past.iter().map(event).collect())),
        ("shows-past", false.into()),
    ])
}

/// Written with one digit after the point, and not with what an `f32` adds.
fn tenths(value: f32) -> f64 {
    (f64::from(value) * 10.0).round() / 10.0
}

/// By the clock of the computer, as in the official client.
fn event(event: &BlessingEvent) -> Value {
    let at = Timestamp::from_second(event.at.into()).unwrap_or_default().to_zoned(TimeZone::system());
    Value::map([
        ("at", at.strftime("%Y-%m-%d, %H:%M:%S").to_string().into()),
        ("text", event.text.as_str().into()),
        ("kind", if event.is_gain { "gain" } else { "loss" }.into()),
    ])
}

#[cfg(test)]
mod tests;
