// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which part of the world the small map shows, and its picture.

use kinetix_core::{FLOORS, GROUND_FLOOR, Position, light_color};
use kinetix_explored::Explored;
use kinetix_render::Point;

/// Of the picture, in interface pixels.
pub const WIDTH: u32 = 106;
pub const HEIGHT: u32 = 109;
/// Each step makes a tile twice as large. At zero it has one pixel.
const ZOOMS: (i8, i8) = (-1, 2);
/// One step to the side, in pixels.
const STEP: f64 = 12.0;
const WORLD: f64 = 65536.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// In tiles, and parts of them.
    center: (f64, f64),
    pub floor: u8,
    zoom: i8,
}

impl Default for View {
    fn default() -> Self {
        Self { center: (0.0, 0.0), floor: GROUND_FLOOR, zoom: 0 }
    }
}

impl View {
    /// Pixels of a tile.
    fn scale(&self) -> f64 {
        2.0_f64.powi(self.zoom.into())
    }

    /// Never outside the world.
    fn look_at(&mut self, x: f64, y: f64) {
        let scale = self.scale();
        let inside = |at: f64, size: u32| {
            let half = f64::from(size) / scale / 2.0;
            at.clamp(half, WORLD - half)
        };
        self.center = (inside(x, WIDTH), inside(y, HEIGHT));
    }

    /// Puts the middle of a tile in the middle, on its floor.
    pub fn center_on(&mut self, at: Position) {
        self.floor = at.z;
        self.look_at(f64::from(at.x) + 0.5, f64::from(at.y) + 0.5);
    }

    /// By pixels.
    pub fn drag(&mut self, x: f64, y: f64) {
        let scale = self.scale();
        self.look_at(self.center.0 + x / scale, self.center.1 + y / scale);
    }

    /// By steps, to the right and down.
    pub fn scroll(&mut self, x: i8, y: i8) {
        let tiles = (STEP / self.scale()).round();
        self.look_at(self.center.0 + tiles * f64::from(x.signum()), self.center.1 + tiles * f64::from(y.signum()));
    }

    pub fn zoom(&mut self, steps: i8) {
        self.zoom = self.zoom.saturating_add(steps).clamp(ZOOMS.0, ZOOMS.1);
        self.look_at(self.center.0, self.center.1);
    }

    pub fn show(&mut self, floor: u8) {
        self.floor = floor.min(FLOORS - 1);
    }

    /// The tile of the first pixel, with its part.
    fn corner(&self) -> (f64, f64) {
        let scale = self.scale();
        (self.center.0 - f64::from(WIDTH) / scale / 2.0, self.center.1 - f64::from(HEIGHT) / scale / 2.0)
    }

    /// Column and line of the first and of the last tile that is seen.
    pub fn corners(&self) -> ((u16, u16), (u16, u16)) {
        let ((x, y), scale) = (self.corner(), self.scale());
        let tile = |at: f64| at.clamp(0.0, f64::from(u16::MAX)) as u16;
        let end = |at: f64, size: u32| tile(at + (f64::from(size) - 1.0) / scale);
        ((tile(x), tile(y)), (end(x, WIDTH), end(y, HEIGHT)))
    }

    /// What is under a point of the picture.
    pub fn tile_at(&self, at: Point) -> Option<Position> {
        let ((x, y), scale) = (self.corner(), self.scale());
        let tile = |from: f64, at: f32| {
            let tile = (from + f64::from(at) / scale).floor();
            (0.0..WORLD).contains(&tile).then_some(tile as u16)
        };
        Some(Position { x: tile(x, at.x)?, y: tile(y, at.y)?, z: self.floor })
    }

    /// The pixel in the middle of a tile. It may be out of the picture.
    pub fn place_of(&self, at: Position) -> (i32, i32) {
        let ((x, y), scale) = (self.corner(), self.scale());
        let place = |tile: u16, from: f64| ((f64::from(tile) + 0.5 - from) * scale).floor() as i32;
        (place(at.x, x), place(at.y, y))
    }

    /// Each pixel has the color of the tile in its corner.
    // ASSUMED(15.40): seen from far, where a pixel has four tiles, the official client may mix them.
    pub fn picture(&self, explored: &Explored) -> Vec<u8> {
        let mut pixels = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let at = self.tile_at(Point { x: x as f32, y: y as f32 });
                let [red, green, blue] = light_color(at.map_or(0, |at| explored.color(at)));
                pixels.extend([red, green, blue, u8::MAX]);
            }
        }
        pixels
    }
}
