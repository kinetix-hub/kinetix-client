// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Steps that are going on. The server says at once where a creature arrives; it is shown sliding there.

use std::collections::{HashMap, VecDeque};

use kinetix_core::{Position, Way};
use kinetix_protocol::Greeting;

pub const TILE: f32 = 32.0;
/// Places are rounded to this part of a pixel, the same for creatures and camera, so that they go together.
const PARTS: f32 = 16.0;
/// What a ground that does not say how slow it is counts as.
const COMMON_GROUND: u16 = 150;
/// A step that comes a little before the last one was all shown waits for it, up to this. The network is never exact.
const MOST_LATE: u64 = 60;
/// Feet do not stop between a step and the next.
const REST: u64 = 60;
const MOST_STEPS: usize = 4;
const LONGEST: f64 = 60_000.0;

/// Milliseconds that a straight step takes: the formula that comes in the greeting, in whole beats of the server.
pub fn step_time(greeting: &Greeting, speed: u16, slowness: u16) -> u64 {
    let [scale, shift, start] = greeting.speed;
    let pace = (scale * (f64::from(speed) + shift).ln() + start + 0.5).floor().max(1.0);
    let slowness = if slowness == 0 { COMMON_GROUND } else { slowness };
    let time = (1000.0 * f64::from(slowness) / pace).floor().clamp(1.0, LONGEST) as u64;
    time.next_multiple_of(greeting.beat.max(1).into())
}

pub fn rounded(pixels: f32) -> f32 {
    (pixels * PARTS).round() / PARTS
}

struct Step {
    from: Position,
    to: Position,
    way: Way,
    starts: u64,
    ends: u64,
}

struct Walk {
    steps: VecDeque<Step>,
    feet_since: u64,
}

/// How a creature that walks is shown now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    /// The tile it is drawn with, which is the last one it touches: what is before is covered by it.
    pub tile: Position,
    /// Pixels from that tile.
    pub offset: (f32, f32),
    /// The tile it goes to, and pixels from there.
    pub to: Position,
    pub left: (f32, f32),
    pub way: Way,
    /// For how long the feet are moving, and how long a step takes.
    pub feet: (u64, u64),
}

#[derive(Default)]
pub struct Walks {
    walks: HashMap<u32, Walk>,
}

impl Walks {
    pub fn begin(&mut self, id: u32, from: Position, to: Position, now: u64, takes: u64) {
        let Some(way) = Way::between(from, to) else {
            self.walks.remove(&id);
            return;
        };
        let walk = self.walks.entry(id).or_insert_with(|| Walk { steps: VecDeque::new(), feet_since: now });
        let last = walk.steps.back().map(|step| (step.to, step.ends));
        let mut starts = now;
        match last {
            Some((to, ends)) if to == from && ends > now && ends <= now + MOST_LATE => starts = ends,
            Some((_, ends)) => {
                walk.steps.clear();
                if now > ends + REST {
                    walk.feet_since = now;
                }
            }
            None => {}
        }
        if walk.steps.len() >= MOST_STEPS {
            walk.steps.pop_front();
        }
        walk.steps.push_back(Step { from, to, way, starts, ends: starts + takes.max(1) });
    }

    pub fn stop_all(&mut self) {
        self.walks.clear();
    }

    /// Everyone who is walking, without those who arrived.
    pub fn shown(&mut self, now: u64) -> impl Iterator<Item = (u32, Shown)> {
        self.walks.retain(|_, walk| {
            while walk.steps.len() > 1 && walk.steps.front().is_some_and(|step| step.ends <= now) {
                walk.steps.pop_front();
            }
            walk.steps.back().is_some_and(|step| now < step.ends + REST)
        });
        self.walks.iter().filter_map(move |(id, walk)| Some((*id, shown(walk, now)?)))
    }
}

fn shown(walk: &Walk, now: u64) -> Option<Shown> {
    let step = walk.steps.front()?;
    let takes = step.ends - step.starts;
    let left = step.ends.saturating_sub(now).min(takes) as f32 / takes as f32 * TILE;
    let (x, y) = step.way.offset();
    let left = (rounded(-(x as f32) * left), rounded(-(y as f32) * left));
    let has_arrived = now >= step.ends;
    let tile = if has_arrived {
        step.to
    } else {
        Position { x: step.from.x.max(step.to.x), y: step.from.y.max(step.to.y), z: step.to.z }
    };
    let across = |to: u16, tile: u16| (f32::from(to) - f32::from(tile)) * TILE;
    let offset = (left.0 + across(step.to.x, tile.x), left.1 + across(step.to.y, tile.y));
    Some(Shown { tile, offset, to: step.to, left, way: step.way, feet: (now.saturating_sub(walk.feet_since), takes) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: Position = Position { x: 100, y: 100, z: 7 };

    fn at(x: i32, y: i32) -> Position {
        HOME.moved(x, y, 0).unwrap()
    }

    fn only(walks: &mut Walks, now: u64) -> Option<Shown> {
        walks.shown(now).next().map(|(_, shown)| shown)
    }

    #[test]
    fn the_time_of_a_step_is_the_one_of_the_formula() {
        let greeting = |speed, beat| Greeting {
            player: 1,
            beat,
            speed,
            changes_pvp_frame: false,
            has_expert_mode: false,
            store_images: String::new(),
            coins_in_a_pack: 25,
            chooses_who_finds: false,
        };
        let known = greeting([857.36, 261.29, -4795.01], 50);
        // By hand for the first: a pace of 278, so 539 ms, and beats of 50.
        assert_eq!([110, 220, 500].map(|speed| step_time(&known, speed, 150)), [550, 300, 200]);
        assert!(step_time(&known, 220, 70) < step_time(&known, 220, 250));
        assert_eq!(step_time(&known, 220, 0), step_time(&known, 220, 150));
        // Numbers without sense still give a time.
        for speed in [[f64::NAN; 3], [0.0; 3], [f64::MAX, f64::MIN, f64::INFINITY], [-1.0, -9.0, 0.0]] {
            assert!((1..=65_535).contains(&step_time(&greeting(speed, 0), 0, u16::MAX)), "{speed:?}");
        }
    }

    #[test]
    fn a_step_slides_from_one_tile_to_the_other() {
        for (way, tile) in [(Way::East, at(1, 0)), (Way::West, HOME), (Way::North, HOME), (Way::NorthEast, at(1, 0))] {
            let (x, y) = way.offset();
            let mut walks = Walks::default();
            walks.begin(1, HOME, at(x, y), 1_000, 200);
            let place = |shown: &Shown| {
                (f32::from(shown.tile.x) * TILE + shown.offset.0, f32::from(shown.tile.y) * TILE + shown.offset.1)
            };
            for (now, part) in [(1_000, 0.0), (1_050, 8.0), (1_100, 16.0), (1_150, 24.0), (1_200, 32.0)] {
                let shown = only(&mut walks, now).unwrap();
                assert_eq!(place(&shown), (3_200.0 + part * x as f32, 3_200.0 + part * y as f32), "{way:?} at {now}");
                assert_eq!(shown.tile, if now < 1_200 { tile } else { at(x, y) });
            }
            assert!(only(&mut walks, 1_300).is_none());
        }
    }

    #[test]
    fn steps_that_come_early_or_late_do_not_jump() {
        let mut walks = Walks::default();
        let mut place = 0.0;
        // Each step takes 200 ms, and the news come up to 15 ms before or after.
        let news: Vec<u64> = (0..20).map(|step| 1_000 + step * 200 + step * 7 % 30).collect();
        for now in 1_000..5_300 {
            for (step, _) in news.iter().enumerate().filter(|(_, at)| **at == now) {
                walks.begin(1, at(step as i32, 0), at(step as i32 + 1, 0), now, 200);
            }
            let Some(shown) = only(&mut walks, now) else { continue };
            let next = f32::from(shown.to.x - 100) * TILE + shown.left.0;
            assert!((0.0..=0.5).contains(&(next - place)), "from {place} to {next} at {now}");
            assert_eq!(shown.feet.0, now - 1_000);
            place = next;
        }
        assert_eq!(place, 20.0 * TILE);
    }

    #[test]
    fn who_is_taken_elsewhere_does_not_slide() {
        let mut walks = Walks::default();
        walks.begin(1, HOME, at(1, 0), 0, 200);
        walks.begin(1, at(1, 0), at(9, 0), 50, 200);
        assert!(only(&mut walks, 60).is_none());
        for step in 0..100 {
            walks.begin(1, at(step, 0), at(step + 1, 0), 100, 1);
        }
        assert!(walks.walks[&1].steps.len() <= MOST_STEPS);
    }
}
