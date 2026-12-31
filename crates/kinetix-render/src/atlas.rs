// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Packs small pictures into one texture. Shelves are enough for interface images and letters.

use crate::images::Region;

struct Shelf {
    top: u32,
    height: u32,
    used: u32,
}

pub struct Upload {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

pub struct Atlas {
    width: u32,
    height: u32,
    shelves: Vec<Shelf>,
    pub pending: Vec<Upload>,
}

impl Atlas {
    pub fn new((width, height): (u32, u32)) -> Self {
        Self { width, height, shelves: Vec::new(), pending: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.shelves.clear();
        self.pending.clear();
    }

    /// The place of the picture, or `None` when it does not fit.
    pub fn insert(&mut self, width: u32, height: u32, pixels: Vec<u8>) -> Option<(u32, u32)> {
        let place = self.reserve(width, height)?;
        self.pending.push(Upload { x: place.0, y: place.1, width, height, pixels });
        Some(place)
    }

    /// Other pixels in a place that was reserved. What was going to be there is forgotten, so that nothing piles up while
    /// nothing is drawn.
    pub fn replace(&mut self, place: Region, pixels: Vec<u8>) {
        let Region { x, y, width, height } = place;
        self.pending.retain(|other| (other.x, other.y) != (x, y));
        self.pending.push(Upload { x, y, width, height, pixels });
    }

    pub fn reserve(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        let fitting = self
            .shelves
            .iter_mut()
            .filter(|shelf| shelf.height >= height && self.width - shelf.used >= width)
            .min_by_key(|shelf| shelf.height);
        if let Some(shelf) = fitting
            && shelf.height <= height + height / 2 + 2
        {
            let place = (shelf.used, shelf.top);
            shelf.used += width;
            return Some(place);
        }
        let top = self.shelves.last().map_or(0, |shelf| shelf.top + shelf.height);
        if width > self.width || top + height > self.height {
            return None;
        }
        self.shelves.push(Shelf { top, height, used: width });
        Some((0, top))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_never_overlap_and_a_full_atlas_says_so() {
        let mut atlas = Atlas::new((64, 64));
        let mut places = Vec::new();
        while let Some(place) = atlas.insert(10, 7 + places.len() as u32 % 3, Vec::new()) {
            places.push((place, 7 + places.len() as u32 % 3));
        }
        assert!(places.len() >= 30, "{}", places.len());
        for (index, ((x, y), height)) in places.iter().enumerate() {
            assert!(x + 10 <= 64 && y + height <= 64);
            for ((other_x, other_y), other_height) in &places[..index] {
                let apart =
                    x + 10 <= *other_x || other_x + 10 <= *x || y + height <= *other_y || other_y + other_height <= *y;
                assert!(apart);
            }
        }
    }
}
