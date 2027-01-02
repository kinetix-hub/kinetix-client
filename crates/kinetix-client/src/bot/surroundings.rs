// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the routine of the bot sees: how much food is left, whether the character trains, and the dummies, the coins and
//! the corpses that are at hand.

use std::time::Instant;

use kinetix_assets::Flags;
use kinetix_bot::{COINS, Chore, Corpse, DUMMIES, PILE, Pile};
use kinetix_core::Position;
use kinetix_protocol::{Message, Order, Spot, Target};
use kinetix_state::Thing;

use super::ANYWHERE;
use super::ground::Ground;
use crate::hands::Pile as Tile;

/// How far a dummy can be for a weapon that shoots, to the sides and up and down.
const SHOT: (i32, i32) = (7, 5);
/// What the server says when a training begins and ends. It says it in English to everyone.
// ASSUMED(15.40): the texts are the ones of our server.
const BEGINS: [&str; 2] = ["started training", "already training"];
const ENDS: [&str; 3] = ["stopped training", "training has stopped", "training weapon has disappeared"];

#[derive(Debug, Default)]
pub struct Surroundings {
    pub is_training: bool,
    /// Something is being exchanged with another player, so the coins stay as they are.
    is_trading: bool,
    /// The food that the server told, and when. It tells only when something else changes.
    food: (u32, Option<Instant>),
}

impl Surroundings {
    pub fn hear(&mut self, message: &Message) {
        match message {
            Message::Text { text, .. } => {
                let has = |parts: &[&str]| parts.iter().any(|part| text.contains(part));
                if has(&ENDS) {
                    self.is_training = false;
                } else if has(&BEGINS) {
                    self.is_training = true;
                }
            }
            Message::TradeOffer { .. } => self.is_trading = true,
            Message::TradeClosed => self.is_trading = false,
            Message::Player(player) => self.food = (player.food.into(), None),
            _ => {}
        }
    }

    /// Seconds of food left.
    pub fn food(&mut self, now: Instant) -> u32 {
        let (told, at) = &mut self.food;
        let since = now.saturating_duration_since(*at.get_or_insert(now)).as_secs();
        told.saturating_sub(u32::try_from(since).unwrap_or(u32::MAX))
    }

    /// A whole pile in a container that is open. Beside the depot nothing says which ones are of the locker.
    pub fn coins(&self, Ground { state, files }: Ground<'_>) -> Option<Pile> {
        if self.is_trading || state.has_stash_at_hand() {
            return None;
        }
        let is_corpse = |id: u16| files.object(id).is_some_and(|object| object.flags.has(Flags::CORPSE));
        let open = state.containers().iter().filter(|open| open.can_change && !open.has_pages && !open.has_search);
        open.filter(|open| !is_corpse(open.item.id)).find_map(|open| {
            let (_, slot, coin) = (0_u8..)
                .zip(&open.items)
                .filter(|(_, item)| item.amount == PILE)
                .filter_map(|(slot, item)| Some((COINS.iter().position(|coin| *coin == item.id)?, slot, item.id)))
                .min()?;
            Some(Pile { window: open.window, slot, coin })
        })
    }
}

fn dummy_on(ground: Ground<'_>, at: Position) -> Option<Target> {
    let things = ground.state.map().things(at).iter().enumerate();
    things.filter_map(|(index, thing)| Some((u8::try_from(index).ok()?, thing))).find_map(
        |(index, thing)| match thing {
            Thing::Item(item) if DUMMIES.contains(&item.id) => {
                Some(Target { spot: Spot::Tile { at, index }, id: item.id })
            }
            _ => None,
        },
    )
}

/// The nearest one, beside the character or as far as a shot goes.
pub fn dummy(ground: Ground<'_>, is_far: bool) -> Option<Position> {
    let center = ground.state.map().center()?;
    let (wide, high) = if is_far { SHOT } else { (1, 1) };
    let tiles = (-high..=high).flat_map(|y| (-wide..=wide).map(move |x| (x.abs().max(y.abs()), x, y)));
    let found = tiles.filter_map(|(far, x, y)| Some((far, center.moved(x, y, 0)?)));
    found.filter(|(_, at)| dummy_on(ground, *at).is_some()).min_by_key(|(far, at)| (*far, *at)).map(|(_, at)| at)
}

/// What is on top of the tiles beside the character, when nobody stands there.
pub fn corpses(ground: Ground<'_>) -> Vec<Corpse> {
    let Some(center) = ground.state.map().center() else { return Vec::new() };
    let beside = (-1..=1).flat_map(|y| (-1..=1).map(move |x| (x, y))).filter(|side| *side != (0, 0));
    let corpse = |at: Position| {
        let top = Tile::new(ground.state, ground.files, at).to_receive()?;
        let Spot::Tile { index, .. } = top.target.spot else { return None };
        match ground.state.map().things(at).get(usize::from(index))? {
            Thing::Item(item) => Some(Corpse { at, item: item.id, has_loot: item.has_loot }),
            Thing::Creature(_) => None,
        }
    };
    beside.filter_map(|(x, y)| corpse(center.moved(x, y, 0)?)).collect()
}

/// Nothing when what it is about is not there any more.
pub fn order(ground: Ground<'_>, chore: &Chore) -> Option<Order> {
    let carried = |id: u16| Target { spot: ANYWHERE, id };
    let window = ground.state.containers().free_window();
    Some(match *chore {
        Chore::Eat(food) => Order::Use { what: carried(food), window },
        Chore::Exercise { weapon, at } => Order::UseWith(carried(weapon), dummy_on(ground, at)?),
        Chore::Change(Pile { window: container, slot, coin }) => {
            Order::Use { what: Target { spot: Spot::Inside { container, slot }, id: coin }, window }
        }
        Chore::Open { tool, at, corpse } => {
            let top = Tile::new(ground.state, ground.files, at).to_receive()?;
            (top.target.id == corpse).then(|| Order::UseWith(carried(tool), top.target))?
        }
    })
}
