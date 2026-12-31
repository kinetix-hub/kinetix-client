// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The frames under the creatures: who is attacked, followed or pointed at, and who fights whom.

use super::{Creature, MapView, TILE};

const SIDE: usize = TILE as usize;
/// Measured in the picture of a fight in the official tutorial. One inside of the other, as in the official list.
const THICKNESS: usize = 2;
/// Far from the numbers of the sprites of the files. The three bytes under it are the color.
const FIRST: u32 = 0xF000_0000;

impl MapView {
    /// `corner` is the one of the tile where it is seen, in pixels of the picture.
    pub(super) fn frames(&mut self, creature: &Creature, corner: (f32, f32)) {
        for (order, tone) in (0..).zip(creature.frames) {
            let Some([red, green, blue]) = tone else { continue };
            let key = FIRST | order << 24 | u32::from_be_bytes([0, red, green, blue]);
            if self.world.sprites.place(key).is_none() {
                let pixels = picture([red, green, blue], THICKNESS * order as usize);
                self.world.sprites.insert(key, SIDE as u32, SIDE as u32, pixels);
            }
            if let Some(place) = self.world.sprites.place(key) {
                self.world.draw(place, corner.0, corner.1);
            }
        }
    }
}

/// A tile with nothing but a line around it, this far from its border.
fn picture([red, green, blue]: [u8; 3], away: usize) -> Vec<u8> {
    let (first, last) = (away, SIDE - 1 - away);
    let is_line = |at: usize| (first..first + THICKNESS).contains(&at) || (last + 1 - THICKNESS..=last).contains(&at);
    let is_inside = |at: usize| (first..=last).contains(&at);
    let points = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
    points
        .flat_map(|(x, y)| {
            let is_seen = is_inside(x) && is_inside(y) && (is_line(x) || is_line(y));
            if is_seen { [red, green, blue, 255] } else { [0; 4] }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_frame_is_inside_of_the_one_before() {
        let lines = |away| {
            let pixels = picture([255, 0, 0], away);
            (0..SIDE).filter(|x| pixels[(16 * SIDE + x) * 4 + 3] == 255).collect::<Vec<_>>()
        };
        assert_eq!((lines(0), lines(2)), (vec![0, 1, 30, 31], vec![2, 3, 28, 29]));
        assert_eq!(picture([1; 3], 4).iter().filter(|&&part| part == 1).count() / 3, 24 * 24 - 20 * 20);
    }
}
