// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How far what sounds is, and what sounds around the player without anyone asking.

use kinetix_assets::Sounds;
use kinetix_audio::Nearby;
use kinetix_core::{Position, View};
use kinetix_state::{Map, Thing};

/// As many as three steps, for each floor between them.
const FLOOR: u32 = 3;

/// To the side or up and down, whichever is more.
pub fn steps(from: Position, to: Position) -> u32 {
    let aside = from.x.abs_diff(to.x).max(from.y.abs_diff(to.y));
    u32::from(aside) + FLOOR * u32::from(from.z.abs_diff(to.z))
}

/// The fires, the waterfalls and the like that are near, on the floor of the player.
pub fn nearby(map: &Map, sounds: &Sounds) -> Vec<Nearby> {
    let Some(center) = map.center() else { return Vec::new() };
    let mut found: Vec<Nearby> = Vec::new();
    for line in 0..View::LINES {
        for column in 0..View::COLUMNS {
            let Some(at) = center.moved(View::LEFT + column, View::TOP + line, 0) else { continue };
            let far = steps(center, at);
            for thing in map.things(at) {
                let Thing::Item(item) = thing else { continue };
                for &thing in sounds.things_of(item.id) {
                    if sounds.thing(thing).is_none_or(|sound| sound.reach < far) {
                        continue;
                    }
                    match found.iter_mut().find(|near| near.thing == thing) {
                        Some(near) => (near.count, near.steps) = (near.count + 1, near.steps.min(far)),
                        None => found.push(Nearby { thing, count: 1, steps: far }),
                    }
                }
            }
        }
    }
    found.sort_unstable_by_key(|near| near.thing);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_floor_is_as_far_as_three_steps() {
        let from = Position { x: 100, y: 100, z: 7 };
        assert_eq!(steps(from, Position { x: 104, y: 98, z: 7 }), 4);
        assert_eq!(steps(from, Position { x: 99, y: 103, z: 5 }), 9);
    }
}
