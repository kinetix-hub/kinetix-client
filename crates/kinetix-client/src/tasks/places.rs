// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The creatures that the player wants more often, or never, among the bounties.

use kinetix_assets::{Race, Races};
use kinetix_protocol::{Bounties, TaskRequest};
use kinetix_ui::{Interface, Value};

use super::amount;
use crate::cyclopedia::bestiary::{look, name};

/// In bounty points. The first place costs nothing, and each one after the second costs this much more.
const PLACE_PRICE: u64 = 300;
const CLEAR_PRICE: u64 = 10;
/// The easiest creatures never come in the tasks.
const LEAST_DIFFICULTY: u8 = 2;

#[derive(Debug, Default)]
pub struct Places {
    is_shown: bool,
    /// In small letters.
    filter: String,
    picked: Option<u16>,
}

fn is_used(bounties: &Bounties, race: u16) -> bool {
    bounties.places.iter().any(|place| place.wanted == race || place.unwanted == race)
}

impl Places {
    /// Returns whether something is to be shown in another way.
    pub fn follow(&mut self, is_shown: bool, filter: &str) -> bool {
        let filter = filter.to_lowercase();
        let has_changed = (self.is_shown, &self.filter) != (is_shown, &filter);
        if self.is_shown && !is_shown {
            self.picked = None;
        }
        (self.is_shown, self.filter) = (is_shown, filter);
        has_changed
    }

    pub fn pick(&mut self, race: u16) {
        self.picked = Some(race);
    }

    /// Those that can be chosen, by their names.
    fn listed<'a>(&self, bounties: &Bounties, races: &'a Races) -> Vec<&'a Race> {
        let comes = |race: &&Race| race.is_hunted && !race.is_boss && race.difficulty >= LEAST_DIFFICULTY;
        let is_sought = |race: &&Race| race.name.to_lowercase().contains(&self.filter);
        let free = races.all().filter(comes).filter(|race| !is_used(bounties, race.number));
        let mut listed: Vec<_> = free.filter(is_sought).collect();
        listed.sort_by_cached_key(|race| race.name.to_lowercase());
        listed
    }

    pub fn step(&mut self, steps: isize, bounties: Option<&Bounties>, races: &Races) {
        let Some(bounties) = bounties else { return };
        let listed = self.listed(bounties, races);
        let at = listed.iter().position(|race| Some(race.number) == self.picked);
        let next = at.map_or(0, |at| at.saturating_add_signed(steps).min(listed.len().saturating_sub(1)));
        self.picked = listed.get(next).map(|race| race.number).or(self.picked);
    }

    /// Takes away who is in a place, or puts there the one that was picked.
    pub fn change(&mut self, bounties: &Bounties, place: u16, is_wanted: bool) -> Option<TaskRequest> {
        let there = bounties.places.get(usize::from(place)).filter(|place| place.is_open)?;
        if (if is_wanted { there.wanted } else { there.unwanted }) != 0 {
            return Some(TaskRequest::SetPlace { place, race: None, is_wanted });
        }
        let race = self.picked.filter(|race| !is_used(bounties, *race))?;
        self.picked = None;
        Some(TaskRequest::SetPlace { place, race: Some(race), is_wanted })
    }

    pub fn shown(&self, bounties: &Bounties, points: u64, races: &Races, interface: &Interface) -> Value {
        if !self.is_shown {
            return Value::Nil;
        }
        let names = self.listed(bounties, races).into_iter().map(|race| {
            Value::map([
                ("number", u32::from(race.number).into()),
                ("name", (*race.name).into()),
                ("look", look(Some(race), false)),
                ("is-picked", (Some(race.number) == self.picked).into()),
            ])
        });
        let can_assign = self.picked.is_some_and(|race| !is_used(bounties, race));
        let creature = |race: u16| {
            let is_empty = race == 0;
            let found = races.find(race);
            Value::map([
                ("name", if is_empty { Value::Nil } else { name(found, race) }),
                ("look", if is_empty { Value::Nil } else { look(found, false) }),
                ("is-empty", is_empty.into()),
                ("can-press", if is_empty { can_assign } else { points >= CLEAR_PRICE }.into()),
            ])
        };
        // Only the one after those that are open.
        let next = bounties.places.iter().filter(|place| place.is_open).count();
        let places = bounties.places.iter().enumerate().map(|(number, place)| {
            let price = number as u64 * PLACE_PRICE;
            let hint = match (number == next, points >= price) {
                (false, _) => interface.translate("task-board.places.before", &[]),
                (true, true) => String::new(),
                (true, false) => interface.translate("task-board.no-points", &[]),
            };
            Value::map([
                ("number", (number as u32).into()),
                ("is-open", place.is_open.into()),
                ("wanted", creature(place.wanted)),
                ("unwanted", creature(place.unwanted)),
                ("price", amount(price)),
                ("can-open", hint.is_empty().into()),
                ("hint", hint.into()),
            ])
        });
        Value::map([
            ("names", Value::List(names.collect())),
            ("all", Value::List(places.collect())),
            ("clear-price", amount(CLEAR_PRICE)),
        ])
    }
}
