// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which thing of a tile the player means, and where it is for the server.

use kinetix_assets::{Appearance, Appearances, Flags};
use kinetix_core::Position;
use kinetix_protocol::{CREATURE, Spot, Target};
use kinetix_state::{State, Thing};

/// Something that can be pointed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub target: Target,
    pub creature: Option<u32>,
    /// How many there are, for what comes in piles.
    pub amount: u8,
}

/// A tile as it is told by the server: the ground, what is on it and, in the end, what fell last.
pub struct Pile<'a> {
    at: Position,
    files: &'a Appearances,
    things: &'a [Thing],
}

/// What never is what the player means, if there is something else.
const LYING: [Flags; 4] = [Flags::GROUND, Flags::CLIP, Flags::BOTTOM, Flags::TOP];

fn is_common(object: &Appearance) -> bool {
    !LYING.iter().any(|&flag| object.flags.has(flag))
}

// ASSUMED(15.40): which thing of the tile is meant, in all of these, is as in the OTClient.
impl<'a> Pile<'a> {
    pub fn new(state: &'a State, files: &'a Appearances, at: Position) -> Self {
        Self { at, files, things: state.map().things(at) }
    }

    /// The first thing for which `is` is true, from the one on top.
    fn first(&self, is: impl Fn(Option<&Appearance>) -> bool) -> Option<usize> {
        self.things.iter().position(|thing| match thing {
            Thing::Item(item) => self.files.object(item.id).is_some_and(|object| is(Some(object))),
            Thing::Creature(_) => is(None),
        })
    }

    fn found(&self, index: usize) -> Option<Found> {
        let spot = Spot::Tile { at: self.at, index: u8::try_from(index).ok()? };
        Some(match self.things.get(index)? {
            Thing::Item(item) => Found { target: Target { spot, id: item.id }, creature: None, amount: item.amount },
            Thing::Creature(id) => Found { target: Target { spot, id: CREATURE }, creature: Some(*id), amount: 1 },
        })
    }

    /// Whether something of the tile is seen, and what is below it is not.
    pub fn is_seen(&self) -> bool {
        self.first(|object| {
            object.is_some_and(|object| {
                (object.flags.has(Flags::GROUND) || object.flags.has(Flags::BOTTOM))
                    && !object.flags.has(Flags::NOT_SEEN)
            })
        })
        .is_some()
    }

    pub fn to_look(&self) -> Option<Found> {
        let index =
            self.first(|object| object.is_none_or(|object| is_common(object) && !object.flags.has(Flags::NOT_SEEN)));
        self.found(index.unwrap_or(0))
    }

    pub fn to_use(&self) -> Option<Found> {
        let is_first = |object: &Appearance| {
            object.flags.has(Flags::FORCED_USE) || (is_common(object) && !object.flags.has(Flags::POOL))
        };
        let index = self.first(|object| object.is_some_and(is_first)).or_else(|| {
            let is_solid = |thing: &Thing| match thing {
                Thing::Item(item) => self.files.object(item.id).is_some_and(|object| !object.flags.has(Flags::POOL)),
                Thing::Creature(_) => false,
            };
            self.things.iter().rposition(is_solid)
        });
        self.found(index.unwrap_or(0))
    }

    /// The one on top, even if something lies over it.
    pub fn corpse(&self) -> Option<Found> {
        self.found(self.first(|object| object.is_some_and(|object| object.flags.has(Flags::CORPSE)))?)
    }

    pub fn to_move(&self) -> Option<Found> {
        let is_moved = |object: &Appearance| is_common(object) && !object.flags.has(Flags::FIXED);
        let index = self.first(|object| object.is_some_and(is_moved)).or_else(|| self.first(|object| object.is_none()));
        self.found(index?)
    }

    pub fn creature(&self) -> Option<Found> {
        self.found(self.first(|object| object.is_none())?)
    }

    /// What receives something that is used with it.
    pub fn to_receive(&self) -> Option<Found> {
        let is_meant = |object: &Appearance| object.flags.has(Flags::FORCED_USE);
        let is_other = |object: &Appearance| is_common(object) && !object.flags.has(Flags::POOL);
        let index = self.first(|object| object.is_none());
        let index = index.or_else(|| self.first(|object| object.is_some_and(is_meant)));
        self.found(index.or_else(|| self.first(|object| object.is_some_and(is_other))).unwrap_or(0))
    }
}
