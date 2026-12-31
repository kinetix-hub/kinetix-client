// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the player does while the bot is on, so that the bot leaves it to the player.

use std::time::{Duration, Instant};

use kinetix_assets::{SpellGroup, Spells};
use kinetix_core::Position;
use kinetix_protocol::{Order, Spot, Target};

/// After an attack or a step of the player, long enough for the next one of the player to go first.
const HOLD: Duration = Duration::from_secs(3);
/// A character that did not move for this long is no longer on its way.
const STOPPED: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
pub struct ByHand {
    until: Option<Instant>,
    at: Option<Position>,
    /// The last time that the character moved or was sent somewhere, until it stops.
    goes: Option<Instant>,
    /// The same for who walks with the keys, who has the character for a while after it stops.
    walks: Option<Instant>,
}

impl ByHand {
    pub fn follow(&mut self, orders: &[Order], at: Option<Position>, spells: &Spells, now: Instant) {
        if self.at != at {
            self.at = at;
            self.goes = self.goes.map(|_| now);
            self.walks = self.walks.map(|_| now);
        }
        for order in orders {
            match order {
                Order::Step(_) => self.walks = Some(now),
                order if is_attack(order, spells) => self.until = Some(now + HOLD),
                order if sends(order) => self.goes = Some(now),
                _ => {}
            }
        }
        self.until = self.until.filter(|until| *until > now);
        self.goes = self.goes.filter(|at| *at + STOPPED > now);
        self.walks = self.walks.filter(|at| *at + HOLD > now);
    }

    pub fn attacks(&self) -> bool {
        self.until.is_some()
    }

    /// The character goes to where the player sent it.
    pub fn goes(&self) -> bool {
        self.goes.is_some()
    }

    /// The player has the legs of the character.
    pub fn moves(&self) -> bool {
        self.goes() || self.walks.is_some()
    }

    /// When one of them is over.
    pub fn next(&self) -> Option<Instant> {
        let walks = self.walks.map(|at| at + HOLD);
        self.until.into_iter().chain(self.goes.map(|at| at + STOPPED)).chain(walks).min()
    }
}

/// The server walks to what is on the map before it does something with it.
fn sends(order: &Order) -> bool {
    let is_far = |what: &Target| matches!(what.spot, Spot::Tile { .. });
    match order {
        Order::Path(_) => true,
        Order::Use { what, .. } | Order::Loot { what, .. } => is_far(what),
        Order::UseWith(what, on) => is_far(what) || is_far(on),
        _ => false,
    }
}

fn is_attack(order: &Order, spells: &Spells) -> bool {
    match order {
        Order::Cast { words, .. } => {
            spells.find(words).is_some_and(|(spell, _)| spell.rune.is_none() && spell.group == SpellGroup::Attack)
        }
        Order::UseOn { what, .. } | Order::UseWith(what, _) => {
            spells.of_rune(what.id).is_some_and(|(_, rune)| rune.group == SpellGroup::Attack)
        }
        _ => false,
    }
}
