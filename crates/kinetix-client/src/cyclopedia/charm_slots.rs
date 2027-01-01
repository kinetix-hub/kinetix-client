// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The two places for charms in the page of a creature.

use kinetix_protocol::{BeastLine, Charm, CharmBook};
use kinetix_ui::Value;

use super::bestiary::LAST_STAGE;
use super::charms::{Around, Deed, face, of_kind};
use super::{CHOICE, DATA, take};
use crate::stage::Stage;

/// What must be known of a creature for a minor charm.
const MINOR_STAGE: u8 = 3;

#[derive(Default)]
pub struct Slots {
    /// The creature that is seen, and how much is known of it.
    creature: Option<(u16, u8)>,
    /// The place that is chosen, and whether it is the one of the major charm.
    chosen: Option<bool>,
    /// The name of the charm that would go there.
    charm: String,
    is_stale: bool,
}

fn name(is_major: bool) -> &'static str {
    if is_major { "major" } else { "minor" }
}

/// The charm of a kind that a creature has.
fn held(book: &CharmBook, race: u16, is_major: bool) -> Option<&Charm> {
    let mut all = of_kind(book, is_major).map(|(charm, _)| charm);
    all.find(|charm| charm.used.is_some_and(|(used, _)| used == race))
}

/// The charms that could go to a place, by their names.
fn usable(book: &CharmBook, creature: (u16, u8), is_major: bool) -> Vec<(&'static str, &Charm)> {
    let (_, stage) = creature;
    if stage < if is_major { LAST_STAGE } else { MINOR_STAGE } {
        return Vec::new();
    }
    let free = of_kind(book, is_major).filter(|(charm, _)| charm.tier > 0 && charm.used.is_none());
    let mut all: Vec<_> = free.map(|(charm, kind)| (kind.name, charm)).collect();
    all.sort_by_key(|(name, _)| *name);
    all
}

impl Slots {
    /// Something that it shows is no longer as it was.
    pub fn forget(&mut self) {
        self.is_stale = true;
    }

    /// Returns what the player wants, which is asked first.
    pub fn obey(&mut self, book: &CharmBook, creature: Option<&BeastLine>, stage: &mut Stage) -> Option<Deed> {
        let creature = creature.map(|line| (line.race, line.stage));
        if creature != self.creature {
            let is_same = creature.map(|(race, _)| race) == self.creature.map(|(race, _)| race);
            self.chosen = self.chosen.filter(|_| is_same);
            (self.creature, self.is_stale) = (creature, true);
        }
        if let Some(Value::Text(slot)) = take(stage, "slot") {
            let slot = slot == "major";
            self.chosen = (self.chosen != Some(slot)).then_some(slot);
            self.is_stale = true;
        }
        let charm = stage.text(&format!("{CHOICE}.slot-charm"));
        if charm != self.charm {
            (self.charm, self.is_stale) = (charm, true);
        }
        take(stage, "slot-do")?;
        let (creature, is_major) = (self.creature?, self.chosen?);
        if let Some(charm) = held(book, creature.0, is_major) {
            return Some(Deed::Clear(*charm));
        }
        let usable = usable(book, creature, is_major);
        let (_, charm) = usable.into_iter().find(|(name, _)| *name == self.charm)?;
        Some(Deed::Assign { charm: *charm, race: creature.0 })
    }

    pub fn show(&mut self, book: &CharmBook, around: Around<'_>, stage: &mut Stage) {
        if !std::mem::take(&mut self.is_stale) {
            return;
        }
        let path = format!("{DATA}.slots");
        let Some(creature) = self.creature else {
            stage.change(&path, Value::Nil);
            return;
        };
        let held = |is_major| {
            let (charm, kind) =
                of_kind(book, is_major).find(|(charm, _)| charm.used.is_some_and(|(race, _)| race == creature.0))?;
            Some(Value::map(face(charm, kind)))
        };
        let taken = self.chosen.and_then(|is_major| self::held(book, creature.0, is_major));
        let usable = match self.chosen {
            Some(is_major) if taken.is_none() => usable(book, creature, is_major),
            _ => Vec::new(),
        };
        if !usable.iter().any(|(name, _)| *name == self.charm) {
            self.charm = usable.first().map_or("", |(name, _)| *name).to_owned();
            stage.change(&format!("{CHOICE}.slot-charm"), self.charm.as_str().into());
        }
        let price = taken.and_then(|charm| charm.used).map(|(_, price)| price);
        let is_short = price.is_some_and(|price| around.purse.gold < price.into());
        let has_room = book.free != Some(0);
        let problem = match price {
            Some(_) if is_short => "charms.why.no-gold".into(),
            None if !usable.is_empty() && !has_room => "charms.why.none-left".into(),
            _ => Value::Nil,
        };
        let can_do = if price.is_some() { !is_short } else { has_room && !usable.is_empty() };
        let none = match self.chosen {
            Some(is_major) if price.is_none() => format!("charms.none-{}", name(is_major)).into(),
            _ => Value::Nil,
        };
        let names = usable.iter().map(|(name, _)| (*name).into()).collect();
        let shown = [
            ("major", held(true).unwrap_or(Value::Nil)),
            ("minor", held(false).unwrap_or(Value::Nil)),
            ("chosen", self.chosen.map_or(Value::Nil, |is_major| name(is_major).into())),
            ("charms", Value::List(names)),
            ("none", none),
            ("can-choose", (!usable.is_empty()).into()),
            ("clears", price.is_some().into()),
            ("price", price.unwrap_or_default().into()),
            ("is-short", is_short.into()),
            ("can-do", can_do.into()),
            ("why-not", problem),
        ];
        stage.change(&path, Value::map(shown));
    }
}
