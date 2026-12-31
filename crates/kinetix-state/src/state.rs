// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::{Direction, Position};
use kinetix_protocol::{Greeting, Message, Place, Player, Thing as Told, Tile};

use crate::map::creature_of;
use crate::{Creatures, Map, Mismatch, Thing};

/// Things of a tile that are kept. The server counts on it.
const MOST_THINGS: usize = 10;

/// The files of the game, as far as the order of a tile needs them.
pub trait ItemOrder {
    /// Whether creatures walk over it: ground, borders, walls and doors.
    fn is_below_creatures(&self, item: u16) -> bool;
}

impl<F: Fn(u16) -> bool> ItemOrder for F {
    fn is_below_creatures(&self, item: u16) -> bool {
        self(item)
    }
}

/// Everything known about one session.
#[derive(Debug, Default)]
pub struct State {
    greeting: Option<Greeting>,
    map: Map,
    creatures: Creatures,
    player: Player,
    world_light: (u8, u8),
    world_time: (u8, u8),
    has_ended: bool,
}

impl State {
    /// What the server said when the player came in.
    pub fn greeting(&self) -> Option<&Greeting> {
        self.greeting.as_ref()
    }

    pub fn map(&self) -> &Map {
        &self.map
    }

    pub fn creatures(&self) -> &Creatures {
        &self.creatures
    }

    pub fn player(&self) -> &Player {
        &self.player
    }

    /// Level and color.
    pub fn world_light(&self) -> (u8, u8) {
        self.world_light
    }

    /// Hour and minute.
    pub fn world_time(&self) -> (u8, u8) {
        self.world_time
    }

    pub fn has_ended(&self) -> bool {
        self.has_ended
    }

    /// The creature a message talks about, and where it is.
    pub fn creature_in(&self, place: Place) -> Option<(u32, Position)> {
        let (at, index) = self.find(place).ok()?;
        self.map.things(at).get(usize::from(index)).and_then(|thing| match thing {
            Thing::Creature(id) => Some((*id, at)),
            Thing::Item(_) => None,
        })
    }

    /// Keeps what a message says. Those about something that only happens, like a text or an effect, change nothing.
    pub fn apply(&mut self, message: &Message, order: &impl ItemOrder) -> Result<(), Mismatch> {
        match message {
            Message::Greeting(greeting) => self.greeting = Some(greeting.clone()),
            Message::Map { center, tiles } => {
                self.map.clear();
                self.creatures.all_out_of_sight();
                return self.look(*center, tiles);
            }
            Message::Edge { center, tiles } => return self.look(*center, tiles),
            Message::Tile(tile) => return self.put_tile(tile),
            Message::Added { at, index, thing } => return self.add(*at, (*index).into(), thing),
            Message::Changed { place, thing } => {
                let (at, index) = self.find(*place)?;
                self.take(at, index)?;
                return self.add(at, index.into(), thing);
            }
            Message::Turned { creature, direction, blocks, .. } => {
                let creature = self.creatures.get_mut(*creature)?;
                (creature.direction, creature.blocks) = (*direction, *blocks);
            }
            Message::Removed(place) => {
                let (at, index) = self.find(*place)?;
                self.take(at, index)?;
            }
            Message::Moved { from, to } => return self.walk(*from, *to, order),
            Message::StepRefused(direction) => {
                let own = self.greeting.as_ref().map_or(0, |greeting| greeting.player);
                self.creatures.get_mut(own)?.direction = *direction;
            }
            Message::Creature { id, news } => return self.creatures.change(*id, news),
            Message::WorldLight { level, color } => self.world_light = (*level, *color),
            Message::WorldTime(hour, minute) => self.world_time = (*hour, *minute),
            Message::Player(player) => self.player = *player,
            Message::Ended(_) => self.has_ended = true,
            Message::InWorld
            | Message::Effects(_)
            | Message::EffectEnded { .. }
            | Message::Speech(_)
            | Message::Text { .. }
            | Message::Amount { .. }
            | Message::Channels(_)
            | Message::ChannelOpened { .. }
            | Message::ChannelClosed(_)
            | Message::ChannelVisit { .. }
            | Message::PrivateOpened(_)
            | Message::Later(_) => {}
        }
        Ok(())
    }

    /// Everything is kept even when something does not fit; the first problem is told.
    fn look(&mut self, center: Position, tiles: &[Tile]) -> Result<(), Mismatch> {
        for id in self.map.look_from(center) {
            self.lost_sight_of(id);
        }
        let mut result = Ok(());
        for tile in tiles {
            result = result.and(self.put_tile(tile));
        }
        result
    }

    fn put_tile(&mut self, tile: &Tile) -> Result<(), Mismatch> {
        let things = self.map.things_mut(tile.at).ok_or(Mismatch::OutOfSight(tile.at))?;
        for id in std::mem::take(things).into_iter().filter_map(creature_of) {
            self.lost_sight_of(id);
        }
        let mut result = Ok(());
        for (index, thing) in tile.things.iter().enumerate() {
            result = result.and(self.add(tile.at, index, thing));
        }
        result
    }

    fn lost_sight_of(&mut self, id: u32) {
        if let Ok(creature) = self.creatures.get_mut(id) {
            creature.at = None;
        }
    }

    fn find(&self, place: Place) -> Result<(Position, u8), Mismatch> {
        match place {
            Place::Tile { at, index } => Ok((at, index)),
            Place::Creature(id) => {
                let creature = self.creatures.get(id).ok_or(Mismatch::UnknownCreature(id))?;
                self.index_of(id, creature.at).ok_or(Mismatch::CreatureNotOnMap(id))
            }
        }
    }

    fn index_of(&self, id: u32, at: Option<Position>) -> Option<(Position, u8)> {
        let at = at?;
        let index = self.map.things(at).iter().position(|thing| *thing == Thing::Creature(id))?;
        Some((at, u8::try_from(index).ok()?))
    }

    fn take(&mut self, at: Position, index: u8) -> Result<Thing, Mismatch> {
        let things = self.map.things_mut(at).ok_or(Mismatch::OutOfSight(at))?;
        if usize::from(index) >= things.len() {
            return Err(Mismatch::NoThing { at, index });
        }
        let thing = things.remove(index.into());
        if let Thing::Creature(id) = thing {
            self.lost_sight_of(id);
        }
        Ok(thing)
    }

    fn add(&mut self, at: Position, index: usize, told: &Told) -> Result<(), Mismatch> {
        let (thing, learned) = match told {
            Told::Item(item) => (Thing::Item(item.clone()), Ok(())),
            Told::Creature(creature) => {
                if let Some((_, _, gone)) = creature.new
                    && gone != creature.id
                {
                    self.forget(gone);
                }
                let learned = self.creatures.learn(creature);
                if self.creatures.get(creature.id).is_none() {
                    return learned;
                }
                (Thing::Creature(creature.id), learned)
            }
        };
        let put = self.put(at, index, thing);
        learned.and(put)
    }

    fn put(&mut self, at: Position, index: usize, thing: Thing) -> Result<(), Mismatch> {
        if !self.map.sees(at) {
            return Err(Mismatch::OutOfSight(at));
        }
        let mut result = Ok(());
        if let Thing::Creature(id) = thing {
            let before = self.creatures.get(id).and_then(|creature| creature.at);
            if let Some((before, index)) = self.index_of(id, before) {
                self.take(before, index)?;
                result = Err(Mismatch::TwoPlaces(id));
            }
            self.creatures.get_mut(id)?.at = Some(at);
        }
        let things = self.map.things_mut(at).ok_or(Mismatch::OutOfSight(at))?;
        things.insert(index.min(things.len()), thing);
        // What does not fit is told again when there is room.
        if things.len() > MOST_THINGS
            && let Some(Thing::Creature(id)) = things.pop()
        {
            self.lost_sight_of(id);
        }
        result
    }

    fn forget(&mut self, id: u32) {
        let at = self.creatures.forget(id).and_then(|creature| creature.at);
        if let Some((at, index)) = self.index_of(id, at) {
            // The tile was just seen to have it.
            let _ = self.take(at, index);
        }
    }

    fn walk(&mut self, from: Place, to: Position, order: &impl ItemOrder) -> Result<(), Mismatch> {
        let (at, index) = self.find(from)?;
        let Some(Thing::Creature(id)) = self.map.things(at).get(usize::from(index)) else {
            return Err(Mismatch::NotACreature { at, index });
        };
        let id = *id;
        self.take(at, index)?;
        // After the creatures that are there, under the items that can be picked up.
        let is_loose = |thing: &Thing| matches!(thing, Thing::Item(item) if !order.is_below_creatures(item.id));
        let things = self.map.things(to);
        let index = things.iter().position(is_loose).unwrap_or(things.len());
        self.put(to, index, Thing::Creature(id))?;
        let direction = match (at.x.cmp(&to.x), at.y.cmp(&to.y)) {
            // Who walks diagonally looks to the side.
            (std::cmp::Ordering::Less, _) => Direction::East,
            (std::cmp::Ordering::Greater, _) => Direction::West,
            (_, std::cmp::Ordering::Greater) => Direction::North,
            (_, std::cmp::Ordering::Less) => Direction::South,
            _ => return Ok(()),
        };
        self.creatures.get_mut(id)?.direction = direction;
        Ok(())
    }
}
