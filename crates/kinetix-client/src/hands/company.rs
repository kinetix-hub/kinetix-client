// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the mouse does with creatures: attacks them, follows them and talks to who has something to say.

use kinetix_protocol::{Kind, Order, Spot};

use super::preset::Deed;
use super::{Found, Hands, Place, Reach};
use crate::fight::Mark;
use crate::stage::Stage;

/// How far one can be from who is greeted. The official client does not even ask from farther.
const TALKING: i32 = 3;
const TOO_FAR: &str = "You are too far away.";
const NO_PLAYER: &str = "Select a player to trade with.";

impl Reach<'_> {
    /// The creature of a place, even if it is the player.
    pub(super) fn anyone(&self, place: Place) -> Option<u32> {
        match place {
            Place::Tile(at) => self.pile(at).creature()?.creature,
            Place::Listed(creature) => Some(creature),
            Place::Worn(_) | Place::Inside(..) | Place::Found(..) => None,
        }
    }

    pub(super) fn someone(&self, place: Place) -> Option<u32> {
        let own = self.state.greeting().map(|greeting| greeting.player);
        self.anyone(place).filter(|&creature| Some(creature) != own)
    }

    fn is_near(&self, creature: u32) -> bool {
        let at = self.state.creatures().get(creature).and_then(|creature| creature.at);
        let (Some(at), Some(own)) = (at, self.state.map().center()) else { return false };
        let away = |one: u16, other: u16| (i32::from(one) - i32::from(other)).abs();
        at.z == own.z && away(at.x, own.x).max(away(at.y, own.y)) <= TALKING
    }
}

impl Hands {
    pub(super) fn meet(&mut self, place: Place, reach: &Reach<'_>) {
        if let Some(creature) = reach.someone(place) {
            self.meet_who(creature, reach);
        }
    }

    /// Attacks it, or stops if it already was attacked. Who does not fight is greeted.
    pub(super) fn meet_who(&mut self, creature: u32, reach: &Reach<'_>) {
        let is_npc = reach.state.creatures().get(creature).is_some_and(|creature| creature.kind == Kind::Npc);
        if !is_npc {
            let creature = if reach.fight.attacked() == Some(creature) { 0 } else { creature };
            self.orders.push(Order::Attack { creature, count: 0 });
        } else if reach.is_near(creature) {
            self.orders.push(Order::Greet(creature));
        } else {
            self.refusal = Some(TOO_FAR);
        }
    }

    /// Begins a trade, or answers the one that this player began.
    pub(super) fn offer(&mut self, what: Found, place: Place, reach: &Reach<'_>) {
        let is_player = |id: &u32| {
            reach.state.creatures().get(*id).is_some_and(|creature| matches!(creature.kind, Kind::Player(_)))
        };
        match reach.someone(place).filter(is_player) {
            Some(to) => self.orders.push(Order::OfferTrade { what: what.target, to }),
            None => self.refusal = Some(NO_PLAYER),
        }
    }

    pub(super) fn follow(&mut self, creature: u32, reach: &Reach<'_>) {
        let creature = if reach.fight.followed() == Some(creature) { 0 } else { creature };
        self.orders.push(Order::Follow { creature, count: 0 });
    }

    /// Who is under the pointer, if it could be chosen now.
    pub fn pointed(&self, reach: &Reach<'_>, stage: &Stage) -> Option<u32> {
        if self.carried.is_some() || stage.interface.has_popup() {
            return None;
        }
        reach.someone(reach.place(stage, self.pointer)?)
    }

    /// The tile under the pointer and what one press would use on it. With something in the hands, only the tile.
    // ASSUMED(15.40): the official client says that only what can be used gets the color; which things are those, is by
    // what the smart mouse does with them.
    pub fn mark(&self, reach: &Reach<'_>, stage: &Stage) -> Option<Mark> {
        if stage.interface.has_popup() {
            return None;
        }
        let place @ Place::Tile(at) = reach.place(stage, self.pointer)? else { return None };
        let is_used = !self.is_busy() && reach.first_deed(place) == Deed::Use;
        let item = reach.to_use(place).filter(|_| is_used).and_then(|found| match found.target.spot {
            Spot::Tile { index, .. } => Some(index),
            _ => None,
        });
        Some(Mark { at, item })
    }
}
