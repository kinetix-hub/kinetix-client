// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a tile in sight is for the small map, and for who wants to walk over it.

use kinetix_assets::{Appearance, Appearances, Flags};
use kinetix_core::{Position, View};
use kinetix_explored::{BLOCKED, Explored, Seen};
use kinetix_state::{State, Thing};

fn objects<'a>(things: &'a [Thing], files: &'a Appearances) -> impl DoubleEndedIterator<Item = &'a Appearance> {
    things.iter().filter_map(|thing| match thing {
        Thing::Item(item) => files.object(item.id),
        Thing::Creature(_) => None,
    })
}

/// What stays there when nobody is around.
fn seen(things: &[Thing], files: &Appearances) -> Seen {
    let is_closed = |object: &Appearance| object.flags.has(Flags::BLOCKS_WAY) && object.flags.has(Flags::FIXED);
    let ground = objects(things, files).find(|object| object.flags.has(Flags::GROUND));
    let slowness = ground.map(|ground| ground.slowness).filter(|_| !objects(things, files).any(is_closed));
    let color = objects(things, files).rev().map(|object| object.map_color).find(|color| *color != 0);
    Seen { color: color.unwrap_or(0), slowness }
}

/// Remembers every tile in sight.
pub fn record(state: &State, files: &Appearances, explored: &mut Explored) {
    let Some(center) = state.map().center() else { return };
    let view = View { center };
    let (highest, lowest) = view.floors();
    for floor in highest..=lowest {
        let shift = view.shift(floor);
        for line in 0..View::LINES {
            for column in 0..View::COLUMNS {
                let (x, y) = (View::LEFT + column + shift, View::TOP + line + shift);
                if let Some(at) = center.moved(x, y, i32::from(floor) - i32::from(center.z)) {
                    explored.record(at, seen(state.map().things(at), files));
                }
            }
        }
    }
}

/// How slow a tile is, with what is there now: who stands on it and what can be taken away are not remembered.
pub fn cost(state: &State, files: &Appearances, explored: &Explored, at: Position, crosses: bool) -> u8 {
    let is_in_sight = state.map().center().is_some_and(|center| View { center }.contains(at));
    if !is_in_sight {
        return explored.cost(at);
    }
    let things = state.map().things(at);
    let own = state.greeting().map(|greeting| greeting.player);
    let is_someone = things.iter().any(|thing| match thing {
        Thing::Creature(id) if Some(*id) != own => state.creatures().get(*id).is_some_and(|someone| someone.blocks),
        _ => false,
    });
    let is_closed =
        |object: &Appearance| object.flags.has(Flags::BLOCKS_WAY) || (object.flags.has(Flags::AVOIDED) && !crosses);
    if is_someone || objects(things, files).any(is_closed) { BLOCKED } else { explored.cost(at) }
}
