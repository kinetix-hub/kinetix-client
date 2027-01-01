// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the wall of the daily rewards shows.

use kinetix_protocol::{DailyDeed, DailyGift, DailyGifts, DailyWall, Streak};
use kinetix_ui::{Interface, Value};

use super::{Purse, words};
use crate::clock;

const DAY: f64 = 86_400.0;
/// The most jokers that a character can have.
pub const MOST_JOKERS: u16 = 3;
/// From which streak the emblem is of each metal.
const METALS: [(u16, &str); 3] = [(100, "gold"), (50, "silver"), (25, "bronze")];

pub fn left(at: u32, now: i64) -> Option<u32> {
    u32::try_from(i64::from(at) - now).ok()
}

/// What is left of a time, which has little room.
pub fn short(seconds: u32, interface: &Interface) -> String {
    match (seconds / 3600, seconds / 60 % 60) {
        (0, 0) => interface.translate("rewards.last-minute", &[]),
        (0, minutes) => format!("{minutes}m"),
        (hours, minutes) => format!("{hours}h {minutes}m"),
    }
}

fn percent(seconds: u32) -> f64 {
    (f64::from(seconds) / DAY * 100.0).min(100.0)
}

/// The picture of a day, and how much of it there is.
fn gift(gifts: &[DailyGift]) -> (&'static str, String) {
    let mut name = "scroll";
    let mut amount = "x1".to_owned();
    // The official client looks for these one after the other.
    for gift in gifts {
        match gift {
            DailyGift::Experience { percent, .. } => return ("experience", format!("{percent}%")),
            DailyGift::Wildcards(cards) => (name, amount) = ("wildcards", format!("x{cards}")),
            DailyGift::CosmeticTokens(tokens) if name == "scroll" => {
                (name, amount) = ("cosmetic", format!("x{tokens}"));
            }
            DailyGift::CosmeticTokens(_) | DailyGift::Thing { .. } => {}
        }
    }
    (name, amount)
}

pub fn shown(
    gifts: &DailyGifts,
    wall: &DailyWall,
    purse: Purse,
    now: i64,
    interface: &Interface,
) -> [(&'static str, Value); 12] {
    let waits = left(wall.opens, now).filter(|left| *left > 0);
    let last = gifts.days.len().saturating_sub(1);
    let current = usize::from(wall.day);
    let day = |(place, given): (usize, &[Vec<DailyGift>; 2])| {
        let [free, premium] = given;
        let (picture, amount) = gift(if purse.has_premium { premium } else { free });
        let is_current = place == current;
        let waits = waits.filter(|_| is_current);
        Value::map([
            ("place", (place as u32).into()),
            ("picture", picture.into()),
            ("amount", amount.into()),
            ("is-current", is_current.into()),
            ("is-taken", (place < current).into()),
            ("is-open", (is_current && waits.is_none()).into()),
            ("is-locked", (place > current || waits.is_some()).into()),
            ("is-last", (place == last).into()),
            ("percent", Value::Number(waits.map_or(100.0, percent))),
            ("time", waits.map(|left| short(left, interface)).into_iter().collect::<String>().into()),
        ])
    };
    let (until, jokers) = match wall.state {
        Streak::Runs { until, jokers } => (left(until, now), jokers),
        Streak::Lost { jokers } => (None, jokers),
        _ => (None, 0),
    };
    let (full, time, mark) = match wall.state {
        Streak::Runs { .. } => (until.map_or(0.0, percent), until.map(|left| short(left, interface)), ""),
        Streak::Lost { .. } => (0.0, Some(interface.translate("rewards.expired", &[])), ""),
        Streak::Paused => (100.0, None, "lock"),
        Streak::Taken | Streak::New => (100.0, None, "done"),
    };
    let chance = gifts.chances.get(usize::from(wall.streak)).or(gifts.chances.last()).copied().unwrap_or(0);
    let bonus = if wall.streak == 0 { "no-bonus" } else { "bonus" };
    let metal = METALS.into_iter().find(|(least, _)| wall.streak >= *least).map_or("plain", |(_, name)| name);
    let number = |amount: u64| Value::Number(amount as f64);
    [
        ("days", Value::List(gifts.days.iter().enumerate().map(day).collect())),
        ("premium", purse.has_premium.into()),
        ("begins-again", (wall.streak != 0 && wall.day == 0).into()),
        ("streak", u32::from(wall.streak).into()),
        ("metal", metal.into()),
        (
            "keep",
            Value::map([
                ("percent", Value::Number(full)),
                ("time", time.unwrap_or_default().into()),
                ("mark", mark.into()),
                ("runs", matches!(wall.state, Streak::Runs { .. }).into()),
                ("about", words::streak(wall.state, until, interface).into()),
            ]),
        ),
        ("needs", if jokers > MOST_JOKERS { format!(">{MOST_JOKERS}") } else { jokers.to_string() }.into()),
        ("needs-more", (u64::from(jokers) > purse.jokers).into()),
        ("bonus", interface.translate(&format!("rewards.{bonus}"), &[("chance", chance.into())]).into()),
        ("cosmetic", number(purse.cosmetic)),
        ("jokers", number(purse.jokers)),
        ("access", number(purse.access)),
    ]
}

pub fn deed(deed: &DailyDeed, interface: &Interface) -> Value {
    let hint = if deed.by_support { interface.translate("rewards.past.by-support", &[]) } else { String::new() };
    Value::map([
        ("at", clock::moment(deed.at.into()).into()),
        ("streak", u32::from(deed.streak).to_string().into()),
        ("text", interface.server_text(&deed.text).into()),
        ("by-support", deed.by_support.into()),
        ("hint", hint.into()),
    ])
}
