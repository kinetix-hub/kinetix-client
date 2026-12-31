// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::collections::HashMap;

/// Pixels of each side of a layer of the texture.
pub(crate) const LAYER_SIDE: u32 = 2048;
pub(crate) const LAYER_BYTES: u64 = LAYER_SIDE as u64 * LAYER_SIDE as u64 * 4;
/// The largest sprite. Each cell has one of them or up to four smaller ones, all of the same shape.
const CELL_SIDE: u32 = 64;
const CELLS_PER_LINE: u32 = LAYER_SIDE / CELL_SIDE;
const CELLS_PER_LAYER: u32 = CELLS_PER_LINE * CELLS_PER_LINE;
/// When there is no room, this part of the cells is freed at once, so it does not happen for each sprite.
const FREED_PART: usize = 8;

/// Where a sprite is in the texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpritePlace {
    pub(crate) x: u16,
    pub(crate) y: u16,
    pub(crate) layer: u8,
    pub width: u8,
    pub height: u8,
}

#[derive(Clone, Default)]
struct Cell {
    sprites: Vec<u32>,
    size: (u32, u32),
    last_used: u64,
}

impl Cell {
    fn has_room(&self) -> bool {
        self.sprites.len() < (CELL_SIDE / self.size.0 * (CELL_SIDE / self.size.1)) as usize
    }
}

pub(crate) struct SpriteUpload {
    pub place: SpritePlace,
    pub pixels: Vec<u8>,
}

/// The sprites that are on the graphics card. When the limit is reached, the ones not seen for longest leave.
pub struct Sprites {
    places: HashMap<u32, SpritePlace>,
    cells: Vec<Cell>,
    free: Vec<u32>,
    /// Cells that still take one more sprite, by size.
    open: HashMap<(u32, u32), u32>,
    most_layers: u8,
    frame: u64,
    pub(crate) pending: Vec<SpriteUpload>,
}

impl Sprites {
    /// Each layer takes 16 MB of the graphics card, only when it is needed.
    pub fn new(most_layers: u8) -> Self {
        Self {
            places: HashMap::new(),
            cells: Vec::new(),
            free: Vec::new(),
            open: HashMap::new(),
            most_layers: most_layers.max(1),
            frame: 1,
            pending: Vec::new(),
        }
    }

    pub fn next_frame(&mut self) {
        self.frame += 1;
    }

    pub fn len(&self) -> usize {
        self.places.len()
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    pub(crate) fn layers(&self) -> u32 {
        self.cells.len() as u32 / CELLS_PER_LAYER
    }

    /// Where the sprite is, if it is on the card. It then stays there at least until the next frame.
    pub fn place(&mut self, id: u32) -> Option<SpritePlace> {
        let place = *self.places.get(&id)?;
        let line = u32::from(place.y) / CELL_SIDE + u32::from(place.layer) * CELLS_PER_LINE;
        let index = line * CELLS_PER_LINE + u32::from(place.x) / CELL_SIDE;
        self.cells.get_mut(index as usize)?.last_used = self.frame;
        Some(place)
    }

    /// Returns false when the sprite cannot be kept: wrong size, or everything on the card is on the screen.
    pub fn insert(&mut self, id: u32, width: u32, height: u32, pixels: Vec<u8>) -> bool {
        let fits = |side| matches!(side, 32 | 64);
        if !fits(width) || !fits(height) || pixels.len() != (width * height * 4) as usize {
            return false;
        }
        if self.places.contains_key(&id) {
            return true;
        }
        let Some(index) = self.cell_for((width, height)) else {
            return false;
        };
        let Some(cell) = self.cells.get_mut(index as usize) else {
            return false;
        };
        let part = cell.sprites.len() as u32;
        let columns = CELL_SIDE / width;
        cell.sprites.push(id);
        cell.last_used = self.frame;
        if cell.has_room() {
            self.open.insert((width, height), index);
        }
        let in_layer = index % CELLS_PER_LAYER;
        let place = SpritePlace {
            x: (in_layer % CELLS_PER_LINE * CELL_SIDE + part % columns * width) as u16,
            y: (in_layer / CELLS_PER_LINE * CELL_SIDE + part / columns * height) as u16,
            layer: (index / CELLS_PER_LAYER) as u8,
            width: width as u8,
            height: height as u8,
        };
        self.places.insert(id, place);
        self.pending.push(SpriteUpload { place, pixels });
        true
    }

    fn cell_for(&mut self, size: (u32, u32)) -> Option<u32> {
        if let Some(open) = self.open.remove(&size) {
            return Some(open);
        }
        if self.free.is_empty() {
            if self.layers() < u32::from(self.most_layers) {
                let first = self.cells.len() as u32;
                self.cells.resize((first + CELLS_PER_LAYER) as usize, Cell::default());
                self.free.extend((first..first + CELLS_PER_LAYER).rev());
            } else {
                self.free_oldest();
            }
        }
        let index = self.free.pop()?;
        self.cells.get_mut(index as usize)?.size = size;
        Some(index)
    }

    /// What was drawn in the last frame stays, because it is most likely in the next one too.
    fn free_oldest(&mut self) {
        let mut old: Vec<(u64, u32)> = (0..)
            .zip(&self.cells)
            .filter(|(_, cell)| cell.last_used + 1 < self.frame)
            .map(|(index, cell)| (cell.last_used, index))
            .collect();
        old.sort_unstable();
        old.truncate((self.cells.len() / FREED_PART).max(1));
        for &(_, index) in &old {
            let Some(cell) = self.cells.get_mut(index as usize) else { continue };
            for id in cell.sprites.drain(..) {
                self.places.remove(&id);
            }
            self.open.retain(|_, open| *open != index);
            self.free.push(index);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert(sprites: &mut Sprites, id: u32, (width, height): (u32, u32)) -> bool {
        sprites.insert(id, width, height, vec![0; (width * height * 4) as usize])
    }

    #[test]
    fn sprites_of_every_size_never_overlap() {
        let mut sprites = Sprites::new(1);
        let sizes = [(32, 32), (32, 64), (64, 32), (64, 64)];
        let count = 1500;
        for id in 0..count {
            assert!(insert(&mut sprites, id, sizes[id as usize % 4]));
        }
        let mut used = vec![false; (64 * 64) as usize];
        for id in 0..count {
            let place = sprites.place(id).unwrap();
            for y in 0..u32::from(place.height) / 32 {
                for x in 0..u32::from(place.width) / 32 {
                    let at = (u32::from(place.y) / 32 + y) * 64 + u32::from(place.x) / 32 + x;
                    assert!(!std::mem::replace(&mut used[at as usize], true), "sprite {id}");
                }
            }
        }
    }

    #[test]
    fn the_limit_holds_and_what_is_on_the_screen_stays() {
        let mut sprites = Sprites::new(1);
        for id in 0..10_000 {
            sprites.next_frame();
            sprites.pending.clear();
            assert!(sprites.place(0).is_some() || id == 0);
            assert!(insert(&mut sprites, id, (64, 64)));
            assert!(sprites.len() <= CELLS_PER_LAYER as usize);
        }
        assert_eq!(sprites.layers(), 1);
        assert!(sprites.place(9_999).is_some() && sprites.place(1).is_none());
    }

    #[test]
    fn more_than_fits_in_one_frame_is_refused() {
        let mut sprites = Sprites::new(1);
        let kept = (0..2000).filter(|&id| insert(&mut sprites, id, (64, 64))).count();
        assert_eq!(kept, CELLS_PER_LAYER as usize);
        assert!(!insert(&mut sprites, 5000, (48, 32)) && !sprites.insert(5001, 32, 32, vec![0; 5]));
    }
}
