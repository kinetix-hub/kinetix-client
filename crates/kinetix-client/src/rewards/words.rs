// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is told of the day under the pointer, and of the streak.

use kinetix_protocol::{DailyGift, DailyGifts, DailyWall, Streak};
use kinetix_ui::{Interface, Value};

use super::Purse;
use super::wall::{MOST_JOKERS, left, short};
use crate::clock;

/// A day, and whether it is its gift or what is below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointed {
    Gift(usize),
    State(usize),
}

pub fn pointed(days: usize, interface: &Interface) -> Option<Pointed> {
    if !interface.is_pointed("#reward-wall .reward-day") {
        return None;
    }
    (0..days).find_map(|day| {
        if interface.is_pointed(&format!("#reward-wall .reward-gift-{day}")) {
            return Some(Pointed::Gift(day));
        }
        interface.is_pointed(&format!("#reward-wall .reward-state-{day}")).then_some(Pointed::State(day))
    })
}

pub fn about(
    pointed: Pointed,
    gifts: &DailyGifts,
    wall: &DailyWall,
    purse: Purse,
    now: i64,
    interface: &Interface,
) -> String {
    match pointed {
        Pointed::Gift(day) => {
            gifts.days.get(day).map(|given| gift(given, purse.has_premium, interface)).unwrap_or_default()
        }
        Pointed::State(day) => state(day, wall, now, interface),
    }
}

/// What a day gives to this account, and what it would give to a premium one.
fn gift([free, premium]: &[Vec<DailyGift>; 2], has_premium: bool, interface: &Interface) -> String {
    let given = if has_premium { premium } else { free };
    let mut lines = vec![interface.translate("rewards.about.gives", &[])];
    for (place, gift) in given.iter().enumerate() {
        let better = premium.get(place).filter(|_| !has_premium);
        let (text, more) = match (gift, better) {
            (DailyGift::CosmeticTokens(amount), better) => {
                let more = match better {
                    Some(DailyGift::CosmeticTokens(more)) if more > amount => Some(more.to_string()),
                    _ => None,
                };
                (interface.translate("rewards.gifts.cosmetic", &[("count", u32::from(*amount).into())]), more)
            }
            (DailyGift::Wildcards(amount), better) => {
                let more = match better {
                    Some(DailyGift::Wildcards(more)) if more > amount => Some(more.to_string()),
                    _ => None,
                };
                (interface.translate("rewards.gifts.wildcards", &[("count", u32::from(*amount).into())]), more)
            }
            (DailyGift::Experience { minutes, percent }, better) => {
                let more = match better {
                    Some(DailyGift::Experience { percent: more, .. }) if more > percent => Some(format!("{more}%")),
                    _ => None,
                };
                let values: [(&str, Value); 2] =
                    [("minutes", u32::from(*minutes).into()), ("percent", u32::from(*percent).into())];
                (interface.translate("rewards.gifts.experience", &values), more)
            }
            (DailyGift::Thing { name, amount, .. }, _) => {
                (format!("{amount} {}", interface.server_text(&titled(name))), None)
            }
        };
        let more = more.map(|more| interface.translate("rewards.gifts.with-premium", &[("amount", more.into())]));
        lines.push(format!("• {text}{}", more.unwrap_or_default()));
    }
    lines.join("\n")
}

/// The official client writes the name of the scroll itself, with each word like this.
fn titled(name: &str) -> String {
    let word = |word: &str| {
        let mut letters = word.chars();
        letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>()).unwrap_or_default()
    };
    name.split(' ').map(word).collect::<Vec<_>>().join(" ")
}

fn state(day: usize, wall: &DailyWall, now: i64, interface: &Interface) -> String {
    let say = |name: &str| interface.translate(&format!("rewards.about.{name}"), &[]);
    match day.cmp(&wall.day.into()) {
        std::cmp::Ordering::Less => return say("taken"),
        std::cmp::Ordering::Greater => return say("locked"),
        std::cmp::Ordering::Equal => {}
    }
    if let Some(left) = left(wall.opens, now).filter(|left| *left > 0) {
        return interface.translate("rewards.about.opens-in", &[("time", short(left, interface).into())]);
    }
    let mut lines = vec![say("open"), say(if wall.at_shrine { "at-shrine" } else { "away" })];
    if let Streak::Runs { until, .. } = wall.state
        && let Some(left) = left(until, now)
    {
        lines.push(hurry(left, interface));
    }
    lines.join("\n")
}

fn hurry(left: u32, interface: &Interface) -> String {
    let time = match left {
        ..60 => interface.translate("rewards.less-than-minute", &[]),
        _ => clock::left_minutes(left),
    };
    interface.translate("rewards.about.hurry", &[("time", time.into())])
}

/// What happens to the streak, beside its bar.
pub fn streak(state: Streak, until: Option<u32>, interface: &Interface) -> String {
    let say = |name: &str| interface.translate(&format!("rewards.about.{name}"), &[]);
    match state {
        Streak::Taken => say("done"),
        Streak::Lost { jokers } => interface.translate("rewards.about.lost", &[("count", u32::from(jokers).into())]),
        Streak::Paused => say("paused"),
        Streak::New => say("first"),
        Streak::Runs { jokers, .. } => {
            let mut lines = vec![hurry(until.unwrap_or(0), interface)];
            if jokers > 0 {
                let count = [("count", u32::from(jokers.min(MOST_JOKERS)).into())];
                lines.push(interface.translate("rewards.about.uses", &count));
            }
            lines.join("\n")
        }
    }
}
