// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which small pictures of the game are among the images of the interface. There are many more of them than there is
//! room for, so the ones that were not seen for the longest time give their place to others.

use std::collections::HashMap;

/// Side of the place each one has.
pub const PICTURE: u32 = 32;
/// Places are asked in squares with this many on each side.
pub const BLOCK: u32 = 8;
/// Together they use a tenth of the texture.
pub(crate) const MOST_BLOCKS: usize = 4;
/// The side and the blocks of the ones that do not come with the game.
pub const LARGE: u32 = 64;
pub(crate) const LARGE_BLOCKS: usize = 1;

struct Cell {
    key: Option<u32>,
    seen: u64,
}

pub struct Pictures {
    most_blocks: usize,
    cells: Vec<Cell>,
    known: HashMap<u32, usize>,
    frame: u64,
}

impl Pictures {
    pub fn new(most_blocks: usize) -> Self {
        Self { most_blocks, cells: Vec::new(), known: HashMap::new(), frame: 0 }
    }

    pub fn next_frame(&mut self) {
        self.frame += 1;
    }

    /// The place of a picture that is there. It stays at least until the next frame.
    pub fn find(&mut self, key: u32) -> Option<usize> {
        let index = *self.known.get(&key)?;
        self.cells.get_mut(index)?.seen = self.frame;
        Some(index)
    }

    /// Whether there has to be another block before `take`.
    pub fn needs_block(&self) -> bool {
        self.cells.len() < self.most_blocks * (BLOCK * BLOCK) as usize
            && self.cells.iter().all(|cell| cell.key.is_some())
    }

    pub fn add_block(&mut self) {
        self.cells.extend((0..BLOCK * BLOCK).map(|_| Cell { key: None, seen: 0 }));
    }

    /// A place for a new picture. `None` when all of them are on the screen.
    pub fn take(&mut self, key: u32) -> Option<usize> {
        let oldest = self.cells.iter_mut().enumerate().min_by_key(|(_, cell)| (cell.key.is_some(), cell.seen));
        let (index, cell) = oldest.filter(|(_, cell)| cell.key.is_none() || cell.seen < self.frame)?;
        if let Some(old) = cell.key.replace(key) {
            self.known.remove(&old);
        }
        cell.seen = self.frame;
        self.known.insert(key, index);
        Some(index)
    }
}

/// The picture with half of its size: every pixel is the middle of four, and what is clear does not darken it.
pub fn halved(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let pixel = |x: u32, y: u32| {
        let start = ((y * width + x) * 4) as usize;
        pixels.get(start..start + 4).and_then(|pixel| <[u8; 4]>::try_from(pixel).ok()).unwrap_or_default()
    };
    let mut half = Vec::with_capacity(pixels.len() / 4);
    for y in 0..height / 2 {
        for x in 0..width / 2 {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(across, down)| pixel(x * 2 + across, y * 2 + down));
            let alpha: u32 = four.iter().map(|&[.., alpha]| u32::from(alpha)).sum();
            let color = |part: fn([u8; 4]) -> u8| {
                let sum: u32 = four.iter().map(|&four| u32::from(part(four)) * u32::from(four[3])).sum();
                sum.checked_div(alpha).unwrap_or_default() as u8
            };
            half.extend([color(|[red, ..]| red), color(|[_, green, ..]| green), color(|[_, _, blue, _]| blue)]);
            half.push((alpha / 4) as u8);
        }
    }
    half
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_one_not_seen_for_longest_gives_its_place() {
        let mut pictures = Pictures::new(MOST_BLOCKS);
        pictures.next_frame();
        assert!(pictures.needs_block());
        assert_eq!(pictures.take(1), None);
        for _ in 0..MOST_BLOCKS {
            pictures.add_block();
        }
        assert!(!pictures.needs_block());
        let most = MOST_BLOCKS as u32 * BLOCK * BLOCK;
        for key in 0..most {
            assert!(pictures.take(key).is_some());
        }
        // All of them are on the screen.
        assert_eq!(pictures.take(9999), None);
        pictures.next_frame();
        let kept = pictures.find(0).unwrap();
        let place = pictures.take(9999).unwrap();
        assert!(place != kept && pictures.find(9999) == Some(place));
        assert_eq!(pictures.known.len(), most as usize);
        assert_eq!(pictures.find(0), Some(kept));
    }

    #[test]
    fn half_of_a_picture_keeps_its_colors() {
        let red = [200, 0, 0, 255];
        let clear = [0, 0, 0, 0];
        let pixels = [red, clear, red, red, clear, clear, red, red].concat();
        assert_eq!(halved(4, 2, &pixels), [200, 0, 0, 63, 200, 0, 0, 255]);
    }
}
