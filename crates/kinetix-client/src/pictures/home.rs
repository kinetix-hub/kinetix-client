// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What is built in a house, seen from above: every floor from the lowest one up to the one that is looked at.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use kinetix_assets::{Appearance, Appearances, Blueprint, Flags, Sprite};
use kinetix_core::Position;
use kinetix_render::Images;

use super::pieces::{self, Piece, TILE};
use crate::atlas::Camera;
use crate::map::{Figure, MOST_ELEVATION, hook};

pub const PICTURE: &str = "house";
/// More than the largest house needs. With more, the ones that it does not need go.
const MOST_SPRITES: usize = 4096;
/// Each level of a sprite has half of the pixels to each side: 32, 16, 8, 4 and 2 for a tile.
const LEVELS: u32 = 5;

/// A house and how it is looked at.
#[derive(Clone)]
pub struct Seen {
    pub plan: Rc<Blueprint>,
    pub camera: Camera,
}

/// A house with the sprites that it is made of, from below. The corners are counted from the first tile of each floor.
struct Built {
    plan: Rc<Blueprint>,
    floors: Vec<Vec<Piece>>,
}

#[derive(Default)]
pub struct HousePicture {
    seen: Option<Seen>,
    built: Option<Built>,
    /// Every level of each sprite, from the largest one.
    sprites: HashMap<u32, Vec<Sprite>>,
    wanted: HashSet<u32>,
    is_stale: bool,
}

impl HousePicture {
    pub fn show(&mut self, seen: Seen) {
        self.seen = Some(seen);
        self.is_stale = true;
    }

    pub fn hide(&mut self) {
        *self = Self::default();
    }

    /// Keeps a sprite, if it asked for it.
    pub fn hear(&mut self, id: u32, sprite: &Sprite) -> bool {
        let is_wanted = self.wanted.remove(&id);
        if is_wanted {
            self.sprites.insert(id, levels(sprite));
            self.is_stale = true;
        }
        is_wanted
    }

    /// Draws what changed. Returns the sprites that it needs.
    pub fn draw(&mut self, files: &Appearances, broken: &HashSet<u32>, images: &mut Images) -> Vec<u32> {
        let Some(seen) = self.seen.as_ref().filter(|_| self.is_stale) else { return Vec::new() };
        let is_other = self.built.as_ref().is_none_or(|built| !Rc::ptr_eq(&built.plan, &seen.plan));
        if is_other {
            self.built = Some(Built { plan: seen.plan.clone(), floors: floors(&seen.plan, files) });
        }
        let Some(built) = &self.built else { return Vec::new() };
        let needed: HashSet<u32> = built.floors.iter().flatten().map(|piece| piece.sprite).collect();
        if is_other && self.sprites.len() + needed.len() > MOST_SPRITES {
            self.sprites.retain(|id, _| needed.contains(id));
        }
        // What is still on its way is asked for again, as everywhere, until it is here.
        let missing = needed.into_iter().filter(|id| !self.sprites.contains_key(id) && !broken.contains(id));
        let missing: Vec<u32> = missing.collect();
        self.wanted = missing.iter().copied().collect();
        // The house appears at once, and not piece by piece.
        let (width, height) = seen.camera.size;
        let pixels = if missing.is_empty() {
            painted(built, &self.sprites, &seen.camera)
        } else {
            vec![0; (width * height * 4) as usize]
        };
        images.draw(PICTURE, width, height, pixels);
        self.is_stale = !missing.is_empty();
        missing
    }
}

/// From below on each tile: the ground, what is always under the others, what is common and what is always on top.
fn layer(flags: Flags) -> u8 {
    match flags {
        flags if flags.has(Flags::GROUND) || flags.has(Flags::CLIP) => 0,
        flags if flags.has(Flags::BOTTOM) => 1,
        flags if flags.has(Flags::TOP) => 3,
        _ => 2,
    }
}

/// The sprites of each floor, in the order in which the map draws them.
fn floors(plan: &Blueprint, files: &Appearances) -> Vec<Vec<Piece>> {
    let floor = |z: u8| {
        let mut all = Vec::new();
        // The ground of the whole floor comes first, so that it never covers what leans over from a neighbour.
        for is_ground in [true, false] {
            for (y, x) in (0..plan.height).flat_map(|y| (0..plan.width).map(move |x| (y, x))) {
                let things = plan.tile(x, y, z);
                let found = |thing: &kinetix_assets::Furniture| Some((files.object(thing.id)?, thing.amount));
                let things: Vec<(&Appearance, u8)> = things.iter().filter_map(found).collect();
                let hook = hook(things.iter().map(|(object, _)| *object));
                let at = Position { x: plan.corner.x + x, y: plan.corner.y + y, z };
                let corner = (i32::from(x) * TILE, i32::from(y) * TILE);
                let mut elevation = 0;
                for current in 0..4 {
                    for (object, amount) in things.iter().filter(|(object, _)| layer(object.flags) == current) {
                        let is_first = current == 0 && (object.width, object.height) == (1, 1);
                        if is_first == is_ground {
                            let raised = if current == 3 { 0 } else { elevation };
                            let figure = Figure::item(object, at, hook, *amount);
                            pieces::add(figure, 0, (corner.0 - raised, corner.1 - raised), files, &mut all);
                        }
                        elevation = (elevation + i32::from(object.elevation)).min(MOST_ELEVATION);
                    }
                }
            }
        }
        all
    };
    (0..plan.floors).map(|z| floor(plan.corner.z + z)).collect()
}

/// A sprite and the smaller ones of it. Each point is the middle of the four that it takes the place of.
fn levels(sprite: &Sprite) -> Vec<Sprite> {
    let mut all = vec![sprite.clone()];
    for _ in 1..LEVELS {
        let Some(last) = all.last() else { break };
        let (width, height) = (last.width / 2, last.height / 2);
        let mut pixels = Vec::with_capacity((width * height * 4) as usize);
        for (y, x) in (0..height).flat_map(|y| (0..width).map(move |x| (y, x))) {
            let mut sum = [0_u32; 4];
            for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(right, down)| (x * 2 + right, y * 2 + down)) {
                let [red, green, blue, alpha] = pixel(last, x, y);
                // What is clear does not darken the others.
                for (sum, color) in sum.iter_mut().zip([red, green, blue]) {
                    *sum += u32::from(color) * u32::from(alpha);
                }
                sum[3] += u32::from(alpha);
            }
            let [red, green, blue, alpha] = sum;
            pixels.extend([red, green, blue].map(|color| color.checked_div(alpha).unwrap_or(0) as u8));
            pixels.push((alpha / 4) as u8);
        }
        all.push(Sprite { width, height, pixels });
    }
    all
}

fn pixel(sprite: &Sprite, x: u32, y: u32) -> [u8; 4] {
    let place = (y * sprite.width + x) as usize;
    sprite.pixels.as_chunks::<4>().0.get(place).copied().unwrap_or_default()
}

fn painted(built: &Built, sprites: &HashMap<u32, Vec<Sprite>>, camera: &Camera) -> Vec<u8> {
    let (width, height) = camera.size;
    let mut pixels = vec![[0_u8; 4]; (width * height) as usize];
    // The smallest level that does not have to be made larger.
    let level = (f64::from(TILE) / camera.scale).log2().floor().clamp(0.0, f64::from(LEVELS - 1)) as usize;
    let corner = built.plan.corner;
    for (z, pieces) in built.floors.iter().enumerate().rev() {
        let floor = corner.z + z as u8;
        if floor < camera.floor {
            break;
        }
        let (x, y) = camera.corner(floor);
        let first = (f64::from(corner.x) - x, f64::from(corner.y) - y);
        for piece in pieces {
            let Some(sprite) = sprites.get(&piece.sprite).and_then(|levels| levels.get(level)) else { continue };
            // Sizes in tiles, whatever the level is.
            let tiles = |pixels: u32| f64::from(pixels << level) / f64::from(TILE);
            let place = |at: i32, shift: i32| f64::from(at + TILE - shift) / f64::from(TILE);
            let left = (first.0 + place(piece.at.0, piece.shift.0) - tiles(sprite.width)) * camera.scale;
            let top = (first.1 + place(piece.at.1, piece.shift.1) - tiles(sprite.height)) * camera.scale;
            let seen = |start: f64, tiles: f64, size: u32| {
                let end = (start + tiles * camera.scale).round().clamp(0.0, size.into());
                start.round().clamp(0.0, size.into()) as u32..end as u32
            };
            let source = |at: u32, start: f64, tiles: f64, size: u32| {
                let part = (f64::from(at) + 0.5 - start) / (tiles * camera.scale);
                ((part * f64::from(size)).max(0.0) as u32).min(size - 1)
            };
            for line in seen(top, tiles(sprite.height), height) {
                let from = source(line, top, tiles(sprite.height), sprite.height);
                for column in seen(left, tiles(sprite.width), width) {
                    let over = pixel(sprite, source(column, left, tiles(sprite.width), sprite.width), from);
                    if let Some(under) = pixels.get_mut((line * width + column) as usize) {
                        *under = put_over(*under, over);
                    }
                }
            }
        }
    }
    pixels.into_flattened()
}

fn put_over(under: [u8; 4], over: [u8; 4]) -> [u8; 4] {
    match over[3] {
        0 => return under,
        255 => return over,
        _ => {}
    }
    let (share, left) = (u32::from(over[3]) * 255, u32::from(under[3]) * (255 - u32::from(over[3])));
    let whole = share + left;
    let mix = |over: u8, under: u8| ((u32::from(over) * share + u32::from(under) * left) / whole) as u8;
    [mix(over[0], under[0]), mix(over[1], under[1]), mix(over[2], under[2]), (whole / 255) as u8]
}
