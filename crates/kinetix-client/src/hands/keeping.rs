// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What goes to the stash, and what the search in the locker found.

use kinetix_assets::Flags;
use kinetix_core::ItemParts;
use kinetix_protocol::{Item, Order, Spot, Stow, Target};
use kinetix_state::Thing;
use kinetix_ui::Value;

use super::amount::{Amount, Purpose};
use super::{Found, Hands, Place, Reach};
use crate::stage::Stage;

/// The same window asks before the containers inside of others are sorted.
const QUESTION: &str = "container-question";
const IS_SILENT: &str = "layout.containers.stow-silent";
/// The most that is taken from the stash at once.
const MOST_STACKED: u32 = 10_000;
const MOST_APART: u32 = 100;

impl Reach<'_> {
    pub(super) fn item_of(&self, found: Found) -> Option<&Item> {
        match found.target.spot {
            Spot::Worn(slot) => self.state.worn(slot),
            Spot::Inside { container, slot } => self.state.containers().get(container)?.items.get(usize::from(slot)),
            Spot::Tile { at, index } => match self.state.map().things(at).get(usize::from(index)) {
                Some(Thing::Item(item)) => Some(item),
                _ => None,
            },
            Spot::Found { in_inbox, place } => self.item_found(in_inbox, place),
        }
    }

    fn item_found(&self, in_inbox: bool, place: u8) -> Option<&Item> {
        let found = self.state.found()?;
        let (_, items) = if in_inbox { &found.inbox } else { &found.depot };
        items.get(usize::from(place))
    }

    /// Something that the search found.
    pub(super) fn found(&self, in_inbox: bool, place: u8) -> Option<Found> {
        let item = self.item_found(in_inbox, place)?;
        let target = Target { spot: Spot::Found { in_inbox, place }, id: item.id };
        Some(Found { target, creature: None, amount: item.amount })
    }

    /// What can be done with it at the stash: put it there, or what is inside of it.
    pub(super) fn stows(&self, place: Place, found: Found) -> Option<Stow> {
        if !self.state.has_stash_at_hand() || !matches!(place, Place::Worn(_) | Place::Inside(..)) {
            return None;
        }
        let object = self.object(found)?;
        if object.parts.has(ItemParts::CONTAINER) {
            return (!object.flags.has(Flags::CORPSE)).then_some(Stow::Contents);
        }
        let is_whole = self.item_of(found).is_some_and(|item| item.left.is_none_or(|(_, is_new)| is_new));
        (is_whole && self.files.trade(found.target.id).market.is_some()).then_some(Stow::Alike)
    }
}

impl Hands {
    /// Asks how many, when there is more than one.
    pub(super) fn stow(&mut self, found: Found, reach: &Reach<'_>, stage: &mut Stage) {
        match reach.pile_of(found) {
            0 | 1 => self.orders.push(Order::Stow { what: found.target, how: Stow::Amount(1) }),
            most => self.amount = Some(Amount::ask(Purpose::Stow(found.target), most.into(), stage)),
        }
    }

    /// It does not come back to where it was, so that it is asked first.
    pub(super) fn stow_contents(&mut self, found: Found, stage: &mut Stage) {
        if stage.is_true(IS_SILENT) {
            self.orders.push(Order::Stow { what: found.target, how: Stow::Contents });
            return;
        }
        self.emptied = Some(found.target);
        stage.change(QUESTION, Value::map([("kind", "stow".into()), ("silent", false.into())]));
        stage.open_window(QUESTION);
    }

    /// Answers that question.
    pub fn answer_stow(&mut self, is_agreed: bool) {
        let emptied = self.emptied.take().filter(|_| is_agreed);
        self.orders.extend(emptied.map(|what| Order::Stow { what, how: Stow::Contents }));
    }

    /// Takes something out of the stash, where there are so many.
    // ASSUMED(15.40): as with what is dragged, one alone needs no question, and Ctrl takes all.
    pub fn take_out(&mut self, id: u16, kept: u32, asks: bool, reach: &Reach<'_>, stage: &mut Stage) {
        let is_pile = reach.files.object(id).is_some_and(|object| object.flags.has(Flags::COUNTED));
        let most = kept.min(if is_pile { MOST_STACKED } else { MOST_APART });
        if most > 1 && (asks || !self.held.ctrl) {
            self.amount = Some(Amount::ask(Purpose::TakeOut(id), most, stage));
        } else if most > 0 {
            self.orders.push(Order::TakeFromStash { id, amount: most });
        }
    }
}
