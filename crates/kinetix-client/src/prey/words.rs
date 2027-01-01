// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The explanation of each part of a prey, written below all of them while the pointer is over it.

use std::time::Instant;

use kinetix_assets::Races;
use kinetix_protocol::PreyState;
use kinetix_ui::{Interface, Value};

use super::slot::Slot;
use super::{Money, bonus_name, left};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Current,
    FreeTime,
    List,
    Any,
    Bonus,
    Confirm,
    Creatures,
    UnlockByStore,
    UnlockByPremium,
    AutoBonus,
    Lock,
}

/// The class of each one in the window. What is over another comes first.
pub const PARTS: [(&str, Part); 11] = [
    ("prey-free", Part::FreeTime),
    ("prey-list-roll", Part::List),
    ("prey-any-roll", Part::Any),
    ("prey-bonus-roll", Part::Bonus),
    ("prey-confirm", Part::Confirm),
    ("prey-creatures", Part::Creatures),
    ("prey-by-store", Part::UnlockByStore),
    ("prey-by-premium", Part::UnlockByPremium),
    ("prey-auto-bonus", Part::AutoBonus),
    ("prey-lock", Part::Lock),
    ("prey-current", Part::Current),
];

const FULL_STAR: char = '\u{2605}';
const EMPTY_STAR: char = '\u{2606}';
const STARS: u8 = 10;

type Lines = Vec<(&'static str, String)>;

/// The stars of the bonus, in letters.
fn stars(slot: &Slot) -> String {
    let stars = slot.bonus().map_or(0, |bonus| bonus.stars);
    (0..STARS).map(|star| if star < stars { FULL_STAR } else { EMPTY_STAR }).collect()
}

/// What an active prey is, in the window and at the side.
pub fn of_active(slot: &Slot, interface: &Interface) -> String {
    let PreyState::Active { quarry, bonus, left: seconds } = &slot.state else { return String::new() };
    interface.translate(
        "prey.about.active",
        &[
            ("name", quarry.name.clone().into()),
            ("left", left((*seconds).into(), interface).into()),
            ("stars", stars(slot).into()),
            ("bonus", interface.translate(&format!("prey.bonus.{}", bonus_name(Some(bonus))), &[]).into()),
        ],
    )
}

/// What its bonus does.
pub fn of_bonus(slot: &Slot, interface: &Interface) -> String {
    let key = format!("prey.gives.{}", bonus_name(slot.bonus()));
    let percent = slot.bonus().map_or(0, |bonus| bonus.percent);
    interface.translate(&key, &[("percent", u32::from(percent).into())])
}

pub fn of(part: Part, slot: &Slot, now: Instant, races: &Races, money: Money, interface: &Interface) -> Lines {
    let is_inactive = slot.is_inactive();
    let percent = slot.bonus().map_or(0, |bonus| bonus.percent);
    let bonus = interface.translate(&format!("prey.bonus.{}", bonus_name(slot.bonus())), &[]);
    let values = |price: u32, what: &str| {
        [
            ("percent", Value::from(u32::from(percent))),
            ("bonus", bonus.clone().into()),
            ("name", slot.picked_name(races).unwrap_or_default().into()),
            ("left", left(slot.free_in(now), interface).into()),
            ("price", price.into()),
            ("what", if what.is_empty() { Value::from("") } else { interface.translate(what, &[]).into() }),
        ]
    };
    let text = |name: &str| ("plain", interface.translate(&format!("prey.about.{name}"), &values(0, "")));
    let beware = |price: u8, what: &str| {
        ("beware", interface.translate("prey.about.beware", &values(price.into(), &format!("prey.{what}"))))
    };
    let to_store = || ("store", interface.translate("prey.about.to-store", &[]));
    let way = |name: &str| text(&format!("{name}-{}", if is_inactive { "first" } else { "other" }));
    let after = || text(if is_inactive { "after-first" } else { "after-other" });
    match part {
        Part::Current => match &slot.state {
            PreyState::Locked { .. } => vec![text("locked")],
            PreyState::Inactive => vec![text("inactive")],
            PreyState::Active { .. } => {
                vec![("plain", of_active(slot, interface)), ("plain", of_bonus(slot, interface))]
            }
            _ => Vec::new(),
        },
        Part::FreeTime => vec![text(if slot.is_free(now) { "is-free" } else { "free-in" }), text("free-each")],
        Part::List if slot.is_free(now) || money.has_list() => vec![way("list"), after()],
        Part::List => vec![text("list-short")],
        Part::Any if money.has_any() => vec![way("any"), after()],
        Part::Any => vec![to_store(), text("any-short")],
        Part::Bonus if slot.quarry().is_none() => vec![text("bonus-none")],
        Part::Bonus if money.has_bonus() => vec![text("bonus")],
        Part::Bonus => vec![to_store(), text("bonus")],
        Part::Confirm if slot.confirmed().is_none() => vec![text("confirm-none")],
        Part::Confirm => vec![way("confirm")],
        Part::Creatures => vec![way("creatures")],
        Part::UnlockByStore => vec![text("by-store")],
        Part::UnlockByPremium => vec![text("by-premium")],
        Part::AutoBonus => vec![text("auto-bonus"), ("plain", String::new()), beware(money.bonus, "auto-bonus")],
        Part::Lock => vec![text("lock"), ("plain", String::new()), beware(money.any, "lock")],
    }
}
