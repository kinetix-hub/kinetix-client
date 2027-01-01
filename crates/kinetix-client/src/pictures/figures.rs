// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Somebody as large as on the map, with the mount and the familiar, standing or walking: the previews of the window of
//! the outfits, and the creatures of the day.

use std::collections::{BTreeMap, HashSet};
use std::time::{Duration, Instant};

use kinetix_assets::{Appearances, Sprite};
use kinetix_core::{Direction, Position};
use kinetix_protocol::Outfit;
use kinetix_render::Images;

use super::pieces::{self, Piece, Store, TILE, add, empty, shift_of};
use crate::map::{Body, Creature, Figure, bodies, foot, foot_takes};

/// The ground and the podium of the official windows.
const FLOOR: u16 = 429;
pub const PODIUM: u16 = 35973;
/// How long a tile takes to walk, and how far the ground is from a whole tile.
const TAKES: u64 = 600;
const GROUND: i32 = -16;
const FRAME: u64 = 20;
/// Who is with a familiar leaves it half of the room, and it stands this far.
const WITH_FAMILIAR: i32 = -32;
const FAMILIAR: i32 = 64;
/// More than all of them need at once. With more, the ones that are not seen go.
const MOST_SPRITES: usize = 1024;
const MOST_SHOWN: usize = 64;

/// What is seen. Without an outfit and without a mount nobody is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Posed {
    pub outfit: Outfit,
    pub familiar: u16,
    pub direction: Direction,
    pub walks: bool,
    pub has_floor: bool,
    /// The podium below, or 0.
    pub podium: u16,
    /// What the creature takes of its sprites is in the middle of the picture, and not its place on a tile.
    pub is_centered: bool,
}

struct Shown {
    size: (u32, u32),
    posed: Posed,
    began: Instant,
    /// What was drawn last.
    drawn: Vec<Piece>,
}

/// The previews that are in sight, by the name of the picture.
#[derive(Default)]
pub struct Figures {
    shown: BTreeMap<String, Shown>,
    sprites: Store,
}

impl Figures {
    /// Shows this in the picture. The size of a picture never changes.
    pub fn show(&mut self, name: &str, size: (u32, u32), posed: Posed) {
        if let Some(shown) = self.shown.get_mut(name) {
            shown.posed = posed;
        } else if self.shown.len() < MOST_SHOWN {
            self.shown.insert(name.to_owned(), Shown { size, posed, began: Instant::now(), drawn: Vec::new() });
        }
    }

    pub fn hide(&mut self, name: &str) {
        self.shown.remove(name);
        if self.shown.is_empty() {
            self.sprites = Store::default();
        }
    }

    pub fn hear(&mut self, id: u32, sprite: &Sprite) -> bool {
        self.sprites.hear(id, sprite)
    }

    /// Draws what changed. Returns the sprites that are needed, and in how long something changes again.
    pub fn draw(&mut self, files: &Appearances, broken: &HashSet<u32>, images: &mut Images) -> (Vec<u32>, Duration) {
        let mut next = u64::MAX;
        let now: Vec<_> = self.shown.values().map(|shown| shown.at(files, &mut next)).collect();
        let all: Vec<Piece> = now.iter().flatten().copied().collect();
        let missing = self.sprites.missing(&all, broken, MOST_SPRITES);
        let missing: HashSet<u32> = missing.into_iter().collect();
        for ((name, shown), pieces) in self.shown.iter_mut().zip(now) {
            let is_whole = pieces.iter().all(|piece| {
                !missing.contains(&piece.sprite) && piece.mask.is_none_or(|(mask, _)| !missing.contains(&mask))
            });
            let is_first = images.drawing(name).is_none();
            if (is_whole && pieces != shown.drawn) || is_first {
                let mut whole = empty(shown.size.0, shown.size.1);
                if is_whole {
                    let first = pieces.first().filter(|_| shown.posed.is_centered);
                    let corner = first.map(|piece| self.sprites.corner_of(piece)).unwrap_or_default();
                    self.sprites.put(&mut whole, &pieces, corner);
                    shown.drawn = pieces;
                }
                images.draw(name, whole.width, whole.height, whole.pixels);
            }
        }
        (missing.into_iter().collect(), Duration::from_millis(next.max(1)))
    }
}

impl Shown {
    fn at(&self, files: &Appearances, next: &mut u64) -> Vec<Piece> {
        let time = self.began.elapsed().as_millis() as u64;
        pieces_of(&self.posed, self.size, time, files, next)
    }
}

/// Everything that is seen after some time, from below.
fn pieces_of(posed: &Posed, size: (u32, u32), time: u64, files: &Appearances, next: &mut u64) -> Vec<Piece> {
    let mut pieces = Vec::new();
    if posed.has_floor {
        floor(posed, size, time, files, &mut pieces);
    }
    if posed.walks && posed.has_floor {
        *next = (*next).min(FRAME);
    }
    let moved = if posed.familiar == 0 { 0 } else { WITH_FAMILIAR };
    let middle = (size.0.div_ceil(2) as i32 + moved, size.1.div_ceil(2) as i32);
    let podium = files.object(posed.podium).filter(|_| posed.podium > 0 && !posed.walks);
    if let Some(podium) = podium {
        let figure = Figure::item(podium, Position::default(), 0, 1);
        pieces::add(figure, phase_of(figure, time, files, next), middle, files, &mut pieces);
    }
    let raised = podium.map_or(0, |podium| i32::from(podium.elevation));
    let mut put = |body: Body<'_>, at: (i32, i32)| match body.walking.filter(|_| posed.walks) {
        Some(walking) => {
            let phases = walking.thing.phases.into();
            let each = foot_takes(TAKES, phases);
            *next = (*next).min(each - time % each);
            add(walking, foot(time, TAKES, phases), at, files, &mut pieces);
        }
        None => add(body.still, phase_of(body.still, time, files, next), at, files, &mut pieces),
    };
    let [mount, rider] = bodies(files, &standing(posed.outfit, posed.direction), Position::default());
    if let Some(alone) = rider.filter(|_| posed.is_centered) {
        let [x, y, width, height] = alone.still.thing.front.map(i32::from);
        let half = |start, size| start + if size == 0 { TILE } else { size / 2 };
        put(alone, (middle.0 - half(x, width), middle.1 - half(y, height)));
        return pieces;
    }
    // Who is ridden stands in the middle of the picture, whatever its place on a tile is.
    let (x, y) = mount.or(rider).map(|below| shift_of(below.still)).unwrap_or_default();
    let at = (middle.0 + x - raised, middle.1 + y - raised);
    if let Some(mount) = mount {
        put(mount, at);
    }
    if posed.familiar != 0 {
        let familiar = Outfit { look: posed.familiar, ..Outfit::default() };
        let [_, familiar] = bodies(files, &standing(familiar, posed.direction), Position::default());
        if let Some(familiar) = familiar {
            put(familiar, (middle.0 + FAMILIAR, middle.1));
        }
    }
    if let Some(rider) = rider {
        put(rider, at);
    }
    pieces
}

/// The ground goes to where who walks comes from.
fn floor(posed: &Posed, size: (u32, u32), time: u64, files: &Appearances, pieces: &mut Vec<Piece>) {
    let Some(object) = files.object(FLOOR) else { return };
    let figure = Figure::item(object, Position::default(), 0, 1);
    let walked = if posed.walks { (time * TILE as u64 / TAKES) as i32 % TILE } else { 0 };
    let (x, y) = match posed.direction {
        Direction::North => (0, -walked),
        Direction::South => (0, walked),
        Direction::East => (walked, 0),
        _ => (-walked, 0),
    };
    let first = |walked: i32| -(GROUND + walked).rem_euclid(TILE);
    for top in (first(y)..size.1 as i32).step_by(TILE as usize) {
        for left in (first(x)..size.0 as i32).step_by(TILE as usize) {
            add(figure, 0, (left, top), files, pieces);
        }
    }
}

fn phase_of(figure: Figure<'_>, time: u64, files: &Appearances, next: &mut u64) -> u32 {
    let (phase, left) = files.phase(figure.thing, time).unwrap_or((0, u32::MAX));
    *next = (*next).min(left.into());
    phase
}

fn standing(outfit: Outfit, direction: Direction) -> Creature {
    Creature {
        outfit: outfit.look,
        item: outfit.item,
        colors: outfit.colors,
        addons: outfit.addons,
        mount: outfit.mount,
        mount_colors: outfit.mount_colors,
        direction,
        ..Creature::default()
    }
}

#[cfg(test)]
mod tests;
