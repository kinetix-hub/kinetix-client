// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character wears, for the windows.

use std::time::{Duration, Instant};

use kinetix_assets::{Appearances, Flags};
use kinetix_core::ItemParts;
use kinetix_protocol::Item;
use kinetix_state::State;
use kinetix_ui::Value;
use toml::Value as Kind;

use crate::layouts::Layouts;
use crate::stage::Stage;

const WINDOW: &str = "inventory";
const MINIMIZED: &str = "layout.inventory.minimized";
const PART: &str = "inventory";
/// By the number that the server gives them. The first is where a thing goes when it may go to any of them.
const SLOTS: [&str; 11] =
    ["any", "head", "neck", "back", "torso", "right-hand", "left-hand", "legs", "feet", "finger", "hip"];

/// Which place of the body is at this part of the data.
pub fn slot_of(path: &str) -> Option<u8> {
    let name = path.strip_prefix("inventory.")?;
    SLOTS.iter().position(|slot| *slot == name).and_then(|slot| u8::try_from(slot).ok())
}

pub fn name_of_slot(slot: u8) -> &'static str {
    SLOTS.get(usize::from(slot)).copied().unwrap_or_default()
}

/// Of which things it is told how much time or how many charges are left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Left {
    None,
    /// Only of the ones that were used already.
    Used,
    #[default]
    All,
}

impl Left {
    pub fn new(is_told: bool, is_of_unused: bool) -> Self {
        match (is_told, is_of_unused) {
            (false, _) => Self::None,
            (true, false) => Self::Used,
            (true, true) => Self::All,
        }
    }
}

/// Something that is worn, and since when.
pub type Worn = (Item, Instant);

#[derive(Default)]
pub struct Inventory {
    given: [Option<Worn>; SLOTS.len()],
    is_minimized: bool,
    left: Left,
    /// When the time that something has left is written in another way.
    next: Option<Instant>,
}

impl Inventory {
    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        self.is_minimized = layouts.read(PART).and_then(|kept| kept.as_bool()).unwrap_or(false);
        stage.change(MINIMIZED, Value::Bool(self.is_minimized));
        stage.open_window(WINDOW);
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        stage.change("inventory", Value::Nil);
        *self = Self::default();
    }

    pub fn update(&mut self, now: Instant, state: &State, files: &Appearances, stage: &mut Stage, layouts: &Layouts) {
        let expiry = stage.choices.expiry;
        let left = Left::new(expiry.inventory, expiry.unused);
        let is_due = self.next.is_some_and(|next| next <= now) || left != self.left;
        self.left = left;
        for (slot, (given, name)) in (0..).zip(self.given.iter_mut().zip(SLOTS)) {
            let worn = state.worn(slot);
            let is_same = given.as_ref().map(|(item, _)| item) == worn;
            if is_same && !is_due {
                continue;
            }
            if !is_same {
                *given = worn.map(|item| (item.clone(), now));
            }
            let value = given.as_ref().map_or(Value::Nil, |worn| described(worn, files, now, left));
            stage.change(&format!("inventory.{name}"), value);
        }
        self.next = self.given.iter().flatten().filter_map(|worn| next_change(worn, files, now)).min();
        let is_minimized = stage.is_true(MINIMIZED);
        if is_minimized != self.is_minimized {
            layouts.keep(PART, Some(Kind::Boolean(is_minimized)));
            self.is_minimized = is_minimized;
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.next
    }
}

pub fn described(worn: &Worn, files: &Appearances, now: Instant, left: Left) -> Value {
    let item = &worn.0;
    let is_told = left == Left::All || (left == Left::Used && item.left.is_some_and(|(_, is_new)| !is_new));
    let is_pile = files.object(item.id).is_some_and(|object| object.flags.has(Flags::COUNTED));
    let text = match (item.left, time_left(worn, files, now)) {
        _ if is_pile && item.amount > 1 => Value::Text(item.amount.to_string()),
        _ if !is_told => Value::Nil,
        (_, Some(seconds)) => Value::Text(time(seconds)),
        (Some((charges, _)), None) => Value::Text(charges.to_string()),
        (None, None) => Value::Nil,
    };
    Value::map([
        ("id", u32::from(item.id).into()),
        ("amount", u32::from(item.amount).into()),
        ("count", text),
        // Where its larger mark is among the others.
        ("large-tier", u32::from(item.tier.saturating_sub(1)).into()),
        ("tier", if item.tier > 0 { u32::from(item.tier).into() } else { Value::Nil }),
    ])
}

/// `None` for what does not end, or ends by being used.
fn time_left((item, since): &Worn, files: &Appearances, now: Instant) -> Option<u32> {
    let (seconds, is_new) = item.left?;
    files.object(item.id).filter(|object| object.parts.has(ItemParts::TIME))?;
    // What was never used waits.
    let passed = if is_new { 0 } else { now.saturating_duration_since(*since).as_secs() };
    Some(seconds.saturating_sub(u32::try_from(passed).unwrap_or(u32::MAX)))
}

fn next_change(worn: &Worn, files: &Appearances, now: Instant) -> Option<Instant> {
    let left =
        time_left(worn, files, now).filter(|&left| left > 0 && worn.0.left.is_some_and(|(_, is_new)| !is_new))?;
    let unit = unit(left).0;
    // The text changes one second after the last one that it is right for.
    let seconds = left % unit + 1;
    Some(now + Duration::from_secs(seconds.into()))
}

fn unit(seconds: u32) -> (u32, char) {
    match seconds {
        0..60 => (1, 's'),
        60..3600 => (60, 'm'),
        _ => (3600, 'h'),
    }
}

// ASSUMED(15.40): only the largest unit, which is what fits in the place.
fn time(seconds: u32) -> String {
    let (unit, letter) = unit(seconds);
    format!("{}{letter}", seconds / unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_place_of_the_body_has_a_path() {
        assert_eq!(slot_of("inventory.head"), Some(1));
        assert_eq!(slot_of("inventory.hip"), Some(10));
        assert_eq!(slot_of("inventory.any"), Some(0));
        // What an addon keeps is never a place of the game.
        for path in ["inventory", "inventory.head.id", "addons.x.inventory.head", "inventory.wing"] {
            assert_eq!(slot_of(path), None, "{path}");
        }
    }

    #[test]
    fn the_time_left_fits_in_the_place() {
        assert_eq!([59, 60, 3599, 3600, 90_000].map(time), ["59s", "1m", "59m", "1h", "25h"]);
    }

    #[test]
    fn the_player_chooses_which_things_say_what_is_left() {
        let (files, now) = (Appearances::read(&[]).unwrap(), Instant::now());
        let told = |left, is_new| {
            let worn = (Item { id: 1, left: Some((5, is_new)), ..Item::default() }, now);
            described(&worn, &files, now, left).get("count").cloned().unwrap_or_default()
        };
        let five = Value::Text("5".into());
        assert_eq!([told(Left::All, true), told(Left::All, false)], [five.clone(), five.clone()]);
        assert_eq!([told(Left::Used, true), told(Left::Used, false)], [Value::Nil, five]);
        assert_eq!([told(Left::None, true), told(Left::None, false)], [Value::Nil, Value::Nil]);
        assert_eq!(
            [(false, true), (true, false), (true, true)].map(|(is, all)| Left::new(is, all)),
            [Left::None, Left::Used, Left::All]
        );
    }
}
