// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the hunt asks about the tiles around the character, and what it asks the server for because of it.

use kinetix_assets::{Appearances, Flags};
use kinetix_bot::{Act, Ready, Step};
use kinetix_core::{ItemParts, Position, View, Way};
use kinetix_protocol::{Order, Spot, Target};
use kinetix_state::{State, Thing};

use super::ANYWHERE;
use crate::hands::Pile;

/// How slow a tile is. With `true`, also through what is avoided.
pub type Cost<'a> = &'a dyn Fn(Position, bool) -> u8;

#[derive(Clone, Copy)]
pub struct Ground<'a> {
    pub state: &'a State,
    pub files: &'a Appearances,
}

impl Ground<'_> {
    fn items(&self, at: Position) -> impl Iterator<Item = (usize, u16, bool)> {
        self.state.map().things(at).iter().enumerate().filter_map(|(index, thing)| match thing {
            Thing::Item(item) => Some((index, item.id, item.has_loot)),
            Thing::Creature(_) => None,
        })
    }

    fn has(&self, item: u16, flag: Flags) -> bool {
        self.files.object(item).is_some_and(|object| object.flags.has(flag))
    }

    /// Whether the server knows where to put what is looted. Without that it gives nothing.
    pub fn has_place(&self) -> bool {
        let known = self.state.loot_places();
        known.uses_main || known.places.iter().any(|place| place.loot != 0)
    }

    /// The tiles of this floor on which the server marks something to take.
    pub fn corpses(&self) -> Vec<(Position, usize)> {
        let Some(center) = self.state.map().center() else { return Vec::new() };
        let mut corpses = Vec::new();
        for y in View::TOP..View::TOP + View::LINES {
            for x in View::LEFT..View::LEFT + View::COLUMNS {
                let Some(at) = center.moved(x, y, 0) else { continue };
                let count =
                    self.items(at).filter(|(_, item, has_loot)| *has_loot && self.has(*item, Flags::CORPSE)).count();
                if count > 0 {
                    corpses.push((at, count));
                }
            }
        }
        corpses
    }

    pub fn ready(&self, step: &Step) -> Ready {
        match step {
            Step::Use { at, item } if self.items(*at).any(|(_, id, _)| id == *item) => Ready::Yes,
            // The thing is another one now, as a door that someone opened.
            Step::Use { at, .. } if !self.items(*at).any(|(_, id, _)| self.has(id, Flags::BLOCKS_WAY)) => Ready::Done,
            Step::Use { .. } => Ready::Missing,
            _ => Ready::Yes,
        }
    }

    /// What is on the tile that does not count as a step of a route: a corpse or a box that was opened on the way.
    pub fn is_box(&self, item: u16) -> bool {
        self.files
            .object(item)
            .is_some_and(|object| object.flags.has(Flags::CORPSE) || object.parts.has(ItemParts::CONTAINER))
    }

    /// Nothing when what it is about is not there any more. The ways are asked for in another place.
    pub fn order(&self, act: &Act) -> Option<Order> {
        Some(match *act {
            Act::Go { .. } => return None,
            Act::Step(way) => Order::Step(way),
            Act::Halt => Order::StopWalking,
            Act::LetGo { .. } => Order::Attack { creature: 0, count: 0 },
            Act::Loot { at } => {
                let marked = |(_, item, has_loot): &(usize, u16, bool)| *has_loot && self.has(*item, Flags::CORPSE);
                let (index, id, _) = self.items(at).find(marked)?;
                let spot = Spot::Tile { at, index: u8::try_from(index).ok()? };
                Order::Loot { what: Target { spot, id }, with_others: true }
            }
            Act::Use { at, item } => {
                let (index, id, _) = self.items(at).find(|(_, id, _)| *id == item)?;
                let spot = Spot::Tile { at, index: u8::try_from(index).ok()? };
                Order::Use { what: Target { spot, id }, window: self.state.containers().free_window() }
            }
            Act::UseWith { at, item } => {
                let on = Pile::new(self.state, self.files, at).to_receive()?;
                Order::UseWith(Target { spot: ANYWHERE, id: item }, on.target)
            }
        })
    }

    pub fn looks(&self) -> Way {
        let own = self.state.greeting().and_then(|greeting| self.state.creatures().get(greeting.player));
        let direction = own.map(|own| own.direction).unwrap_or_default();
        Way::ALL.into_iter().find(|way| !way.is_diagonal() && way.facing() == direction).unwrap_or(Way::North)
    }
}
