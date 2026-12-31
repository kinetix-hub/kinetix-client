// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::{FLOORS, Position, View};
use kinetix_protocol::Item;

const COLUMNS: usize = View::COLUMNS as usize;
const LINES: usize = View::LINES as usize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thing {
    Item(Item),
    /// Its number, to be found among the known ones.
    Creature(u32),
}

#[derive(Debug, Clone, Default)]
struct Slot {
    /// Which tile is here now. When it has things, it is in sight.
    at: Position,
    things: Vec<Thing>,
}

/// The tiles in sight. Each one has a fixed place, which the next one to come into view takes from the one that left on
/// the opposite side, so walking moves nothing and the size never changes.
#[derive(Debug)]
pub struct Map {
    center: Option<Position>,
    slots: Vec<Slot>,
}

impl Default for Map {
    fn default() -> Self {
        Self { center: None, slots: vec![Slot::default(); COLUMNS * LINES * View::FLOORS] }
    }
}

impl Map {
    /// Where the player is.
    pub fn center(&self) -> Option<Position> {
        self.center
    }

    /// Everything on a tile, from the ground up. Empty when there is no tile or it is out of sight.
    pub fn things(&self, at: Position) -> &[Thing] {
        self.slots.get(place(at)).filter(|slot| slot.at == at).map_or(&[], |slot| &slot.things)
    }

    /// The tiles in sight that have something, by floor, line and column.
    pub fn tiles(&self) -> impl Iterator<Item = (Position, &[Thing])> {
        let mut tiles: Vec<_> = (self.slots.iter().filter(|slot| !slot.things.is_empty()))
            .map(|slot| (slot.at, &slot.things[..]))
            .collect();
        tiles.sort_unstable_by_key(|(at, _)| *at);
        tiles.into_iter()
    }

    pub(crate) fn sees(&self, at: Position) -> bool {
        self.center.is_some_and(|center| View { center }.contains(at))
    }

    /// Sees from another place. Returns the creatures of the tiles that left the sight.
    pub(crate) fn look_from(&mut self, center: Position) -> Vec<u32> {
        self.center = Some(center);
        let view = View { center };
        let gone = self.slots.iter_mut().filter(|slot| !view.contains(slot.at));
        gone.flat_map(|slot| slot.things.drain(..)).filter_map(creature_of).collect()
    }

    pub(crate) fn clear(&mut self) {
        self.slots.iter_mut().for_each(|slot| slot.things.clear());
    }

    /// To change a tile, which may still have nothing. `None` out of sight.
    pub(crate) fn things_mut(&mut self, at: Position) -> Option<&mut Vec<Thing>> {
        if !self.sees(at) {
            return None;
        }
        let slot = self.slots.get_mut(place(at))?;
        slot.at = at;
        Some(&mut slot.things)
    }
}

pub(crate) fn creature_of(thing: Thing) -> Option<u32> {
    match thing {
        Thing::Creature(id) => Some(id),
        Thing::Item(_) => None,
    }
}

/// Tiles in sight never share a place: they are less than a turn apart in every direction.
fn place(at: Position) -> usize {
    const { assert!(View::FLOORS <= FLOORS as usize) };
    let [column, line, floor] =
        [usize::from(at.x) % COLUMNS, usize::from(at.y) % LINES, usize::from(at.z) % View::FLOORS];
    (floor * LINES + line) * COLUMNS + column
}
