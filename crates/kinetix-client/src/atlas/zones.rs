// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which tiles of the surface are of each subarea.

use kinetix_assets::{Mask, Picture};

const BITS: usize = 64;

/// The tiles of a subarea, one bit for each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    pub subarea: u16,
    /// The first tile, and how many there are to the east and to the south.
    pub at: (i32, i32),
    pub size: (i32, i32),
    tiles: Box<[u64]>,
}

impl Zone {
    pub fn new(mask: &Mask, picture: &Picture) -> Self {
        let mut tiles = vec![0_u64; picture.pixels.len().div_ceil(BITS)];
        for (place, [.., alpha]) in picture.pixels.iter().enumerate() {
            if let Some(word) = tiles.get_mut(place / BITS) {
                *word |= u64::from(*alpha > 0) << (place % BITS);
            }
        }
        let at = (mask.at.x.into(), mask.at.y.into());
        let size = (picture.width as i32, picture.height as i32);
        Self { subarea: mask.subarea, at, size, tiles: tiles.into() }
    }

    pub fn has(&self, (x, y): (i32, i32)) -> bool {
        let (x, y) = (x - self.at.0, y - self.at.1);
        if !(0..self.size.0).contains(&x) || !(0..self.size.1).contains(&y) {
            return false;
        }
        let place = (y * self.size.0 + x) as usize;
        self.tiles.get(place / BITS).is_some_and(|word| (word >> (place % BITS)) & 1 == 1)
    }
}

/// They never have a tile in common.
#[derive(Debug, Default)]
pub struct Zones(Vec<Zone>);

impl Zones {
    pub fn add(&mut self, zones: Vec<Zone>) {
        self.0.extend(zones);
    }

    pub fn at(&self, tile: (i32, i32)) -> Option<u16> {
        self.0.iter().find(|zone| zone.has(tile)).map(|zone| zone.subarea)
    }

    pub fn of(&self, subarea: u16) -> Option<&Zone> {
        self.0.iter().find(|zone| zone.subarea == subarea)
    }
}
