// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the hunt knows of a town: who is talked to, what is traded there and what was brought from the hunt.

use std::collections::BTreeMap;

use kinetix_assets::{Appearances, Flags};
use kinetix_bot::{Bag, Inside, Town, Ware};
use kinetix_core::{ItemParts, Position};
use kinetix_protocol::{Kind, Message, Speech};
use kinetix_state::State;

use super::ground::Ground;

/// The numbers of what the character has in the bank and in the purse.
const BANK: u8 = 0;
const PURSE: u8 = 1;
/// Gold, platinum and crystal coins. They go to the bank, and never to a shop or the stash.
pub const MONEY: [u16; 3] = [3031, 3035, 3043];
/// How NPCs speak.
const VOICES: [u8; 2] = [10, 11];
/// In one deal.
const MOST_STACKED: u32 = 10_000;
const MOST_APART: u32 = 100;
/// Who is talked to has to be this near to be written in a route.
const NEAR: u16 = 3;
/// More than any shop has.
const MOST_WARES: usize = 1_000;

/// What the server says of it.
#[derive(Default)]
pub struct Business {
    partners: Vec<u32>,
    answers: u32,
    wares: Option<Vec<kinetix_protocol::Ware>>,
    /// What the character had when the hunt began.
    before: Option<BTreeMap<u16, u32>>,
}

/// Only what has no tier: a shop and the stash do not take the other ones.
fn belongings(state: &State) -> BTreeMap<u16, u32> {
    let plain = state.belongings().filter(|(id, tier, _)| *tier == 0 && !MONEY.contains(id));
    plain.map(|(id, _, amount)| (id, amount)).collect()
}

impl Business {
    pub fn hear(&mut self, message: &Message) {
        match message {
            Message::NpcTalk(talk) => {
                self.partners.clone_from(&talk.partners);
                if talk.partners.is_empty() {
                    self.wares = None;
                }
            }
            Message::Speech(Speech { mode, .. }) if VOICES.contains(mode) => {
                self.answers = self.answers.wrapping_add(1)
            }
            // Who wants something else than gold is not dealt with.
            Message::Shop(shop) if shop.currency_name.is_empty() && MONEY.contains(&shop.currency) => {
                self.wares = Some(shop.wares.iter().take(MOST_WARES).cloned().collect());
            }
            Message::Shop(_) | Message::ShopClosed => self.wares = None,
            _ => {}
        }
    }

    /// The hunt is on. What comes from now on is loot.
    pub fn begin(&mut self, state: &State) {
        self.before.get_or_insert_with(|| belongings(state));
    }

    pub fn end(&mut self) {
        self.before = None;
    }

    #[cfg(test)]
    pub fn has_hunt(&self) -> bool {
        self.before.is_some()
    }

    fn loot(&self, state: &State) -> Vec<(u16, u32)> {
        let Some(before) = &self.before else { return Vec::new() };
        let had = |id: u16| before.get(&id).copied().unwrap_or_default();
        belongings(state).into_iter().map(|(id, amount)| (id, amount.saturating_sub(had(id)))).collect()
    }

    /// Gives what there is of the town to who decides.
    pub fn look<T>(&self, ground: Ground<'_>, decide: impl FnOnce(&Town<'_>) -> T) -> T {
        let Ground { state, files } = ground;
        let is_pile = |id: u16| files.object(id).is_some_and(|object| object.flags.has(Flags::COUNTED));
        let ware = |ware: &kinetix_protocol::Ware| Ware {
            item: ware.item,
            fluid: ware.fluid,
            weight: ware.weight,
            asks: ware.asks,
            pays: ware.pays,
            most: if is_pile(ware.item) { MOST_STACKED } else { MOST_APART },
        };
        let wares: Option<Vec<_>> = self.wares.as_ref().map(|wares| wares.iter().map(ware).collect());
        decide(&Town {
            npc: &|name| {
                match name {
                    "" => nearest(state),
                    name => npcs(state).find(|(_, other, _)| *other == name),
                }
                .map(|(id, _, at)| (id, at))
            },
            partners: &self.partners,
            answers: self.answers,
            shop: wares.as_deref(),
            money: (state.resource(PURSE), state.resource(BANK)),
            capacity: state.player().free_capacity,
            loot: &|| self.loot(state),
            has_stash: state.has_stash_at_hand(),
            bags: &|| bags(state, files),
        })
    }
}

fn npcs(state: &State) -> impl Iterator<Item = (u32, &str, Position)> {
    let npcs = state.creatures().iter().filter(|(_, creature)| creature.kind == Kind::Npc);
    npcs.filter_map(|(id, creature)| Some((id, creature.name.as_str(), creature.at?)))
}

/// Who would be talked to from where the character is.
pub fn nearest_npc(state: &State) -> Option<String> {
    nearest(state).map(|(_, name, _)| name.to_owned())
}

fn nearest(state: &State) -> Option<(u32, &str, Position)> {
    let own = state.map().center()?;
    let far = |at: Position| at.x.abs_diff(own.x).max(at.y.abs_diff(own.y));
    let near = npcs(state).filter(|(_, _, at)| at.z == own.z && far(*at) <= NEAR);
    near.min_by_key(|(id, _, at)| (far(*at), *id))
}

fn bags(state: &State, files: &Appearances) -> Vec<Bag> {
    let is_bag = |id: u16| {
        let object = files.object(id);
        object.is_some_and(|object| object.parts.has(ItemParts::CONTAINER) && !object.flags.has(Flags::CORPSE))
    };
    let inside = |item: &kinetix_protocol::Item| Inside { item: item.id, amount: item.amount, is_bag: is_bag(item.id) };
    let containers = state.containers().iter();
    containers.map(|open| Bag { window: open.window, things: open.items.iter().map(inside).collect() }).collect()
}
