// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is marked on the map: the frames under the creatures, for who is attacked and who fights whom, the tile under
//! the pointer, and the color over what is pointed at or chosen.

use std::path::Path;

use crate::fight::Lit;

use super::{Creature, MapView, TILE};

const SIDE: usize = TILE as usize;
/// Measured in the picture of a fight in the official tutorial. One inside of the other, as in the official list.
const THICKNESS: usize = 2;
/// Far from the numbers of the sprites of the files. The three bytes under it are the color.
const FIRST: u32 = 0xF000_0000;
/// The numbers of the pictures of the marked tile.
const FIRST_MARK: u32 = 0xE000_0000;
/// Its pictures in a second, as in the official client.
const MARKS: u64 = 16;
/// Milliseconds between two strengths of the color over something. The official client changes it with every picture,
/// which would keep the computer busy for a difference that is not seen.
const PULSE: u32 = 33;

/// The pictures of the tile under the pointer, one after the other.
#[derive(Default)]
pub(super) struct TileMark(Vec<Vec<u8>>);

impl TileMark {
    /// They are side by side in the file. Without it, there is no mark.
    pub(super) fn open(path: &Path) -> Self {
        let Ok((width, height, mut pixels)) = kinetix_render::read_image(path) else { return Self::default() };
        if height as usize != SIDE || !(width as usize).is_multiple_of(SIDE) {
            return Self::default();
        }
        for pixel in pixels.as_chunks_mut::<4>().0 {
            let [red, green, blue, alpha] = pixel.map(u16::from);
            *pixel = [red * alpha / 255, green * alpha / 255, blue * alpha / 255, alpha].map(|part| part as u8);
        }
        let picture = |number: usize| {
            let start = number * SIDE * 4;
            let lines = pixels.chunks_exact(width as usize * 4);
            lines.filter_map(|line| line.get(start..start + SIDE * 4)).flatten().copied().collect()
        };
        Self((0..width as usize / SIDE).map(picture).collect())
    }
}

/// How much of the color there is over something at a moment.
fn strength(now: u64) -> f32 {
    ((now as f64 / 100.0).sin() as f32 * 0.15 + 0.65) * 0.75
}

impl MapView {
    /// The colors over things at this moment, by their number in [`Lit`].
    pub(super) fn light_up(&mut self, now: u64) {
        let strength = strength(now);
        let [pointed, attacked, followed] = [[1.0, 0.882, 0.216], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        self.world.tints = [pointed, attacked, followed].map(|[red, green, blue]| [red, green, blue, strength]);
    }

    /// Everything that is drawn until the next call has this color over it.
    pub(super) fn light(&mut self, lit: Option<Lit>) {
        self.world.tint = lit.map(|lit| lit as u8);
        if lit.is_some() {
            self.next_change = self.next_change.min(PULSE);
        }
    }

    pub(super) fn mark_tile(&mut self, (x, y): (f32, f32), now: u64) {
        let Some(number) = (now * MARKS / 1000).checked_rem(self.tile_mark.0.len() as u64) else { return };
        let key = FIRST_MARK | number as u32;
        if self.world.sprites.place(key).is_none()
            && let Some(pixels) = self.tile_mark.0.get(number as usize)
        {
            self.world.sprites.insert(key, SIDE as u32, SIDE as u32, pixels.clone());
        }
        if let Some(place) = self.world.sprites.place(key) {
            self.world.draw(place, x, y);
        }
        let next = ((now * MARKS / 1000 + 1) * 1000).div_ceil(MARKS);
        self.next_change = self.next_change.min(next.saturating_sub(now) as u32);
    }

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
