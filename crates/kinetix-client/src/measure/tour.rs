// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::time::{Duration, Instant};

use super::{memory, summary};
use crate::map::{Land, MapView};

const OBJECTS: usize = 12_000;
/// Pixels of the world the camera walks each second, the speed of a fast player.
const SPEED: f32 = 320.0;
/// The camera walks this far to each side, in pixels.
const FAR: f32 = 40.0 * 32.0;

#[derive(Clone, Copy, PartialEq)]
enum Step {
    /// Still, for some seconds.
    Still(u64),
    Walk(u64),
    /// Walks with the second window minimized, which must not slow the first one down.
    WalkAlone(u64),
    /// Shows every object of a page before the next one.
    Objects,
}

const STEPS: [(&str, Step); 6] = [
    ("still", Step::Still(6)),
    ("walking", Step::Walk(12)),
    // Nothing new to open this time.
    ("walking the same way", Step::Walk(12)),
    ("walking, second window minimized", Step::WalkAlone(6)),
    ("12000 objects", Step::Objects),
    ("still again", Step::Still(6)),
];

/// Uses the map in the window as a player would and writes how it went after each step.
pub struct Tour {
    step: usize,
    since: Instant,
    first_object: usize,
    last_frame: Option<Instant>,
    last_second: Option<Instant>,
    between_second: Vec<f64>,
    prepared: Vec<f64>,
    /// Frames with something missing and how many sprites were missing in all of them.
    incomplete: (u32, u32),
    /// The highest floor, since when, and how long each one lasted.
    floor: Option<(u8, Instant)>,
    floors: Vec<f64>,
    sent: Vec<f64>,
    between: Vec<f64>,
}

impl Tour {
    pub fn start() -> Self {
        println!("private memory with the window open: {}", memory());
        Self::at(0)
    }

    /// Prepares a frame. `None` when the tour is over; otherwise in how many milliseconds the next one comes.
    pub fn prepare(&mut self, map: &mut MapView, land: &dyn Land, now: u64) -> Option<u32> {
        let &(name, step) = STEPS.get(self.step)?;
        let passed = self.since.elapsed();
        let over = match step {
            Step::Still(seconds) | Step::Walk(seconds) | Step::WalkAlone(seconds) => {
                passed >= Duration::from_secs(seconds)
            }
            Step::Objects => self.first_object >= OBJECTS,
        };
        if over {
            self.finish(name, passed, map);
            return self.prepare(map, land, now);
        }
        let start = Instant::now();
        let next = match step {
            Step::Still(_) => {
                map.look_at(0.0, 0.0);
                map.prepare(land, now)
            }
            Step::Walk(_) | Step::WalkAlone(_) => {
                let walked = passed.as_secs_f32() * SPEED;
                // From one side to the other and back, along both diagonals.
                let across = (walked % (4.0 * FAR) - 2.0 * FAR).abs() - FAR;
                let down = ((walked * 0.7 + FAR) % (4.0 * FAR) - 2.0 * FAR).abs() - FAR;
                map.look_at(across, down);
                map.prepare(land, now);
                0
            }
            Step::Objects => {
                if map.prepare_objects(self.first_object) == u32::MAX {
                    self.first_object += MapView::OBJECTS;
                }
                0
            }
        };
        self.incomplete.0 += u32::from(map.missing > 0);
        self.incomplete.1 += map.missing;
        if self.floor.is_none_or(|(floor, _)| floor != map.highest)
            && let Some((_, since)) = self.floor.replace((map.highest, start))
        {
            self.floors.push((start - since).as_secs_f64() * 1000.0);
        }
        self.prepared.push(start.elapsed().as_secs_f64() * 1000.0);
        Some(next)
    }

    /// Whether the second window must be minimized now.
    pub fn hides_second(&self) -> bool {
        matches!(STEPS.get(self.step), Some((_, Step::WalkAlone(_))))
    }

    /// A frame reached the second window.
    pub fn shown_second(&mut self) {
        let now = Instant::now();
        if let Some(last) = self.last_second.replace(now) {
            self.between_second.push((now - last).as_secs_f64() * 1000.0);
        }
    }

    /// A frame that began to be sent to the card at `start` reached the screen.
    pub fn shown(&mut self, start: Instant) {
        let now = Instant::now();
        self.sent.push((now - start).as_secs_f64() * 1000.0);
        if let Some(last) = self.last_frame.replace(now) {
            self.between.push((now - last).as_secs_f64() * 1000.0);
        }
    }

    fn finish(&mut self, name: &str, passed: Duration, map: &MapView) {
        println!("== {name}: {} frames in {:.1} s", self.between.len() + 1, passed.as_secs_f64());
        println!("make the list: {}", summary(&mut self.prepared));
        println!("incomplete frames: {}, sprites missing in them: {}", self.incomplete.0, self.incomplete.1);
        let brief = self.floors.iter().filter(|time| **time < 300.0).count();
        println!("changes of the highest floor: {}, {brief} of them after less than 0.3 s", self.floors.len());
        println!("send to the card: {}", summary(&mut self.sent));
        println!("between frames: {}", summary(&mut self.between));
        if self.last_second.is_some() {
            let frames = self.between_second.len() + 1;
            println!("second window: {frames} frames, between them {}", summary(&mut self.between_second));
        }
        println!(
            "drawn: {}, on the card: {} sprites and {} MB, failures: {}, private memory: {}",
            map.world.len(),
            map.world.sprites.len(),
            map.world.card_bytes() >> 20,
            map.failures,
            memory()
        );
        *self = Self::at(self.step + 1);
    }

    fn at(step: usize) -> Self {
        Self {
            step,
            since: Instant::now(),
            first_object: 0,
            last_frame: None,
            last_second: None,
            between_second: Vec::new(),
            prepared: Vec::new(),
            incomplete: (0, 0),
            floor: None,
            floors: Vec::new(),
            sent: Vec::new(),
            between: Vec::new(),
        }
    }
}
