// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Which part of the world is seen, and how large. Everything is measured in tiles and in pixels of the picture.

use std::time::{Duration, Instant};

use kinetix_core::{FLOORS, GROUND_FLOOR, Position};
use kinetix_render::Point;
use kinetix_ui::Value;

use super::take_from;
use crate::stage::Stage;

/// Of the picture of the world, in interface pixels.
const SIZE: (u32, u32) = (491, 413);
/// Pixels of a tile there, from the farthest to the nearest, and at first.
const SCALES: (f64, f64) = (0.5, 16.0);
const FIRST_SCALE: f64 = 2.0;
/// One step to the side, in pixels.
const STEP: f64 = 10.0;
const TURN: Duration = Duration::from_millis(250);
const WORLD: f64 = 65536.0;
/// What is seen before it is known where the character is.
pub const START: Position = Position { x: 32369, y: 32215, z: GROUND_FLOOR };

/// A change of the scale that goes on.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Turn {
    since: Instant,
    from: f64,
    to: f64,
    /// What stays in its place.
    around: (f64, f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    /// Of the picture, in interface pixels.
    pub size: (u32, u32),
    scales: (f64, f64),
    /// In tiles, and parts of them.
    center: (f64, f64),
    pub floor: u8,
    pub scale: f64,
    turn: Option<Turn>,
}

impl Default for Camera {
    fn default() -> Self {
        Self::new(SIZE, SCALES, FIRST_SCALE)
    }
}

impl Camera {
    /// A picture of this size, with so many pixels for a tile: the fewest, the most, and how many at first.
    pub fn new(size: (u32, u32), scales: (f64, f64), first: f64) -> Self {
        let mut camera = Self { size, scales, center: (0.0, 0.0), floor: GROUND_FLOOR, scale: first, turn: None };
        camera.center_on(START);
        camera
    }

    fn look_at(&mut self, x: f64, y: f64) {
        self.center = (x.clamp(0.0, WORLD), y.clamp(0.0, WORLD));
    }

    /// Puts the middle of a tile in the middle, on its floor.
    pub fn center_on(&mut self, at: Position) {
        self.floor = at.z;
        self.look_at(f64::from(at.x) + 0.5, f64::from(at.y) + 0.5);
    }

    /// By pixels.
    pub fn drag(&mut self, x: f64, y: f64) {
        self.look_at(self.center.0 + x / self.scale, self.center.1 + y / self.scale);
    }

    /// By steps, to the right and down.
    pub fn scroll(&mut self, x: i32, y: i32) {
        self.drag(STEP * f64::from(x), STEP * f64::from(y));
    }

    /// The same tiles of another floor.
    pub fn show(&mut self, floor: u8) {
        self.floor = floor.min(FLOORS - 1);
    }

    /// Twice as large for each step, or half of it, around a point of the picture or its middle.
    pub fn zoom(&mut self, steps: i32, around: Option<Point>, now: Instant) {
        let to = self.turn.map_or(self.scale, |turn| turn.to) * 2.0_f64.powi(steps.clamp(-8, 8));
        let to = to.clamp(self.scales.0, self.scales.1);
        let middle = (f64::from(self.size.0) / 2.0, f64::from(self.size.1) / 2.0);
        let around = around.map_or(middle, |at| (at.x.into(), at.y.into()));
        self.turn = (to != self.scale).then_some(Turn { since: now, from: self.scale, to, around });
    }

    /// Goes where the player asked for in a window. `home` is where the middle of the compass leads to.
    pub fn obey(
        &mut self,
        choice: &str,
        home: Option<Position>,
        pointer: Option<Point>,
        now: Instant,
        stage: &mut Stage,
    ) {
        let mut asked = |name: &str| take_from(stage, choice, name);
        if let Some(floor) = asked("floor").and_then(|floor| floor.number()) {
            self.show(floor.clamp(0.0, u8::MAX.into()) as u8);
        }
        if let Some(floors) = asked("floors").and_then(|floors| floors.number()) {
            self.show(self.floor.saturating_add_signed(floors as i8));
        }
        if let Some(way) = asked("way") {
            let part = |name: &str| way.get(name).and_then(Value::number).unwrap_or(0.0) as i32;
            match (part("x"), part("y"), home) {
                (0, 0, Some(home)) => self.center_on(home),
                (x, y, _) => self.scroll(x.signum(), y.signum()),
            }
        }
        for (name, around) in [("zoom", None), ("wheel", pointer)] {
            if let Some(steps) = asked(name).and_then(|steps| steps.number()) {
                self.zoom(steps as i32, around, now);
            }
        }
    }

    /// Returns whether it still changes.
    pub fn update(&mut self, now: Instant) -> bool {
        let Some(turn) = self.turn else { return false };
        let passed = (now.saturating_duration_since(turn.since).as_secs_f64() / TURN.as_secs_f64()).min(1.0);
        let scale = turn.from + (turn.to - turn.from) * passed;
        let (x, y) = self.corner(self.floor);
        let under = (x + turn.around.0 / self.scale, y + turn.around.1 / self.scale);
        self.scale = scale;
        let (x, y) = self.corner(self.floor);
        let now_under = (x + turn.around.0 / scale, y + turn.around.1 / scale);
        self.look_at(self.center.0 + under.0 - now_under.0, self.center.1 + under.1 - now_under.1);
        if passed >= 1.0 {
            self.turn = None;
        }
        true
    }

    pub fn turns(&self) -> bool {
        self.turn.is_some()
    }

    /// The tile of a floor in the first pixel, with its part. What is higher is seen more to the left and up.
    pub fn corner(&self, floor: u8) -> (f64, f64) {
        let higher = f64::from(self.floor) - f64::from(floor);
        let first = |center: f64, size: u32| center - f64::from(size) / self.scale / 2.0 + higher;
        (first(self.center.0, self.size.0), first(self.center.1, self.size.1))
    }

    /// Column and line of the first and of the last tile that is seen of a floor.
    pub fn corners(&self, floor: u8) -> ((u16, u16), (u16, u16)) {
        let (x, y) = self.corner(floor);
        let tile = |at: f64| at.clamp(0.0, f64::from(u16::MAX)) as u16;
        let end = |at: f64, size: u32| tile(at + f64::from(size) / self.scale);
        ((tile(x), tile(y)), (end(x, self.size.0), end(y, self.size.1)))
    }

    /// The tile of a floor under a point of the picture.
    pub fn tile_at(&self, at: Point, floor: u8) -> Option<Position> {
        let (x, y) = self.corner(floor);
        let tile = |from: f64, at: f32| {
            let tile = (from + f64::from(at) / self.scale).floor();
            (0.0..WORLD).contains(&tile).then_some(tile as u16)
        };
        Some(Position { x: tile(x, at.x)?, y: tile(y, at.y)?, z: floor })
    }

    /// The pixel in the middle of a tile. It may be out of the picture.
    pub fn place_of(&self, at: Position) -> (i32, i32) {
        let (x, y) = self.corner(at.z);
        let place = |tile: u16, from: f64| ((f64::from(tile) + 0.5 - from) * self.scale).floor() as i32;
        (place(at.x, x), place(at.y, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Position = Position { x: 1000, y: 1000, z: 7 };

    #[test]
    fn a_higher_floor_is_seen_up_and_to_the_left() {
        let mut camera = Camera::default();
        camera.center_on(HOME);
        let middle = camera.place_of(HOME);
        assert_eq!(middle, (245, 206));
        assert_eq!(camera.place_of(Position { z: 5, ..HOME }), (241, 202));
        let at = Point { x: 245.0, y: 206.0 };
        assert_eq!(camera.tile_at(at, 7), Some(HOME));
        assert_eq!(camera.tile_at(at, 5), Some(Position { x: 1002, y: 1002, z: 5 }));
        // The same tiles stay in the middle on another floor.
        camera.show(5);
        assert_eq!(camera.place_of(Position { z: 5, ..HOME }), middle);
        camera.show(200);
        assert_eq!(camera.floor, 15);
    }

    #[test]
    fn what_is_under_the_pointer_stays_there_while_it_gets_larger() {
        let (now, at) = (Instant::now(), Point { x: 100.0, y: 300.0 });
        let mut camera = Camera::default();
        camera.center_on(HOME);
        let under = camera.tile_at(at, 7);
        camera.zoom(1, Some(at), now);
        for milliseconds in [0, 100, 200, 250] {
            assert!(camera.update(now + Duration::from_millis(milliseconds)));
            assert_eq!(camera.tile_at(at, 7), under);
        }
        assert_eq!((camera.scale, camera.update(now + TURN)), (4.0, false));
        // Two turns before the first one ends count both, and there is an end to it.
        for _ in 0..9 {
            camera.zoom(-1, None, now);
        }
        camera.update(now + TURN);
        assert_eq!(camera.scale, 0.5);
        camera.zoom(-1, None, now);
        assert!(!camera.update(now));
    }

    #[test]
    fn a_step_has_the_same_pixels_at_any_scale_and_ends_with_the_world() {
        let mut camera = Camera::default();
        camera.center_on(HOME);
        let before = camera.place_of(HOME);
        camera.scroll(1, -1);
        assert_eq!(camera.place_of(HOME), (before.0 - 10, before.1 + 10));
        camera.drag(-1e9, -1e9);
        assert_eq!(camera.tile_at(Point { x: 0.0, y: 0.0 }, 7), None);
        assert_eq!(camera.corners(7).0, (0, 0));
    }
}
