// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Where the creatures are in the picture, for what is painted over them.

use kinetix_assets::Flags;
use kinetix_core::Position;
use kinetix_render::{Point, Rect};

use super::{Land, MapView, SEEN, TILE};

/// Where a creature on the floor of the camera is seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub creature: u32,
    /// The top left corner of its picture without what leans out of the tile, in pixels of the world.
    pub at: Point,
    /// Something over it hides it.
    pub is_covered: bool,
    /// How strong the light is there.
    pub light: u8,
}

impl MapView {
    pub(super) fn add_spot(&mut self, creature: u32, tile: Position, (x, y): (f32, f32)) {
        const HALF: f32 = (TILE / 2) as f32;
        let shift = self.world.shift;
        let at = Point { x: x - shift.x, y: y - shift.y };
        // Until its middle is on the screen, only a part of it would be seen.
        if Rect::new(0.0, 0.0, SEEN.width, SEEN.height).contains(Point { x: at.x + HALF, y: at.y + HALF }) {
            self.spots.push(Spot { creature, at, is_covered: false, light: u8::MAX });
            self.spot_tiles.push(tile);
        }
    }

    /// What is over them, and the light, are only known after everything was looked at.
    pub(super) fn finish_spots(&mut self, land: &dyn Land) {
        let tiles = std::mem::take(&mut self.spot_tiles);
        let mut spots = std::mem::take(&mut self.spots);
        for (spot, tile) in spots.iter_mut().zip(&tiles) {
            let above = (1..=i32::from(tile.z.saturating_sub(self.highest))).filter_map(|up| tile.moved(up, up, -up));
            spot.is_covered = above.into_iter().any(|above| self.has_ground(land, above));
            spot.light = self.light_at(spot.at);
        }
        (self.spots, self.spot_tiles) = (spots, tiles);
    }

    fn has_ground(&mut self, land: &dyn Land, at: Position) -> bool {
        self.contents.clear();
        land.read(at, &mut self.contents);
        let mut objects = self.contents.items.iter().filter_map(|item| self.appearances.object(item.id));
        objects.any(|object| object.flags.has(Flags::FULL_GROUND) && !object.flags.has(Flags::TRANSLUCENT))
    }

    // ASSUMED(15.40): the strongest of the three colors; the official client takes one number from the light.
    fn light_at(&self, at: Point) -> u8 {
        let light = &self.world.light;
        let tile = |place: f32, first: f32| ((place - first) / light.tile.max(1.0)).round().max(0.0) as usize;
        let index = tile(at.y, light.corner.y) * light.columns as usize + tile(at.x, light.corner.x);
        light.colors.get(index).map_or(u8::MAX, |&[red, green, blue, _]| red.max(green).max(blue))
    }
}
