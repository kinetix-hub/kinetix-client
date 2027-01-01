// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a spell looks like: a small scene that is drawn into one picture of the interface, and begins again by itself.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use kinetix_assets::{Appearances, Deed, Look, Preview, Sprite};
use kinetix_core::{Direction, Position};
use kinetix_render::Images;

use super::{painted, put_at};
use crate::effects::{FLIES, side};
use crate::map::Figure;

/// The picture, and its size in the window of the spells.
pub const PICTURE: &str = "spell-preview";
pub const SIZE: (u32, u32) = (465, 195);
const TILE: i32 = 32;
/// Before the first thing happens, and after the last one.
const BEFORE: u64 = 1000;
const AFTER: u64 = 2000;
/// The ground, who is hit and who casts it, as in the official client.
const FLOOR: u16 = 8284;
const TARGET: u16 = 5787;
const CASTER: (u16, [u8; 4]) = (128, [115, 113, 39, 115]);
/// Something that flies is drawn this often.
const FRAME: u32 = 15;
/// More than a scene needs. Without room it is not drawn.
const MOST_SPRITES: usize = 600;
/// A place of the map where what changes with the place begins again, far from where the map ends.
const MIDDLE: i32 = 960;

#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    Object(u16),
    Caster,
    Effect { id: u16, age: u64 },
    Missile { id: u16, side: (u8, u8) },
}

/// Something that is seen at a moment, in tiles from who casts the spell.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    what: What,
    at: (f32, f32),
}

/// A sprite, the mask of its colors, and the pixel where its corner is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Piece {
    sprite: u32,
    mask: Option<u32>,
    at: (i32, i32),
    shift: (i32, i32),
}

struct Scene {
    spell: u16,
    preview: Preview,
    begins: Instant,
    /// The first tile of what happens, and how many there are.
    first: (i32, i32),
    tiles: (i32, i32),
}

#[derive(Default)]
pub struct SpellPreview {
    scene: Option<Scene>,
    sprites: HashMap<u32, Sprite>,
    wanted: HashSet<u32>,
    /// What was drawn last.
    drawn: Vec<Piece>,
}

impl Scene {
    fn new(spell: u16, preview: &Preview, now: Instant) -> Self {
        let places = preview.steps.iter().flat_map(|(_, deeds)| deeds);
        let is_seen = |deed: &&Deed| matches!(deed, Deed::Effect { .. } | Deed::Missile { .. } | Deed::Put { .. });
        let places = places.filter(is_seen).map(|deed| deed.at());
        let ends = places
            .fold([0; 4], |[left, top, right, bottom], (x, y)| [left.min(x), top.min(y), right.max(x), bottom.max(y)]);
        let [left, top, right, bottom] = ends;
        let tiles = (right - left + 1, bottom - top + 1);
        Self { spell, preview: preview.clone(), begins: now, first: (left, top), tiles }
    }

    /// How long it takes until it begins again.
    fn lasts(&self) -> u64 {
        let steps: u64 = self.preview.steps.iter().map(|(wait, _)| u64::from(*wait)).sum();
        BEFORE + steps + AFTER
    }

    /// What is seen so many milliseconds after it began, from below, and when something else happens.
    fn at(&self, elapsed: u64, lasts: impl Fn(u16) -> Option<u64>) -> (Vec<Seen>, u64) {
        let whole = self.lasts();
        let now = elapsed % whole;
        let mut next = whole - now;
        let on_tile = |what, at: (i32, i32)| Seen { what, at: (at.0 as f32, at.1 as f32) };
        let mut below = vec![on_tile(What::Caster, (0, 0))];
        let (mut effects, mut flying) = (Vec::new(), Vec::new());
        let mut starts = BEFORE;
        let first = std::iter::once((0, &self.preview.first));
        let steps = self.preview.steps.iter().map(|(wait, deeds)| {
            starts += u64::from(*wait);
            (starts, deeds)
        });
        for (starts, deeds) in first.chain(steps) {
            if let Some(left) = starts.checked_sub(now).filter(|left| *left > 0) {
                next = next.min(left);
            }
            // What began before the scene began again may not be over.
            let ages = [now.checked_sub(starts), (elapsed >= whole).then(|| now + whole - starts)];
            for deed in deeds {
                match *deed {
                    Deed::Put { id, at } if now >= starts => below.push(on_tile(What::Object(id), at)),
                    Deed::Target { at } if now >= starts => below.push(on_tile(What::Object(TARGET), at)),
                    Deed::Clear { id, at } if now >= starts => {
                        below.retain(|seen| *seen != on_tile(What::Object(id), at));
                    }
                    Deed::Effect { id, at } => {
                        let is_there = |age: &u64| lasts(id).map_or(*age <= now, |lasts| *age < lasts);
                        let ages = ages.into_iter().flatten().filter(is_there);
                        effects.extend(ages.map(|age| on_tile(What::Effect { id, age }, at)));
                    }
                    Deed::Missile { id, at } => {
                        let (x, y) = (at.0 as f32, at.1 as f32);
                        let takes = x.hypot(y) as u64 * FLIES;
                        for age in ages.into_iter().flatten().filter(|age| *age < takes) {
                            let part = age as f32 / takes as f32;
                            let what = What::Missile { id, side: side(x, y) };
                            flying.push(Seen { what, at: (x * part, y * part) });
                            next = next.min(FRAME.into());
                        }
                    }
                    _ => {}
                }
            }
        }
        // ASSUMED(15.40): as on the map, each line of tiles over the one behind it, and what passes over all of them.
        below.sort_by(|one, other| {
            (one.at.1, one.at.0).partial_cmp(&(other.at.1, other.at.0)).unwrap_or_else(|| 0.cmp(&0))
        });
        below.extend(effects);
        below.extend(flying);
        (below, next)
    }

    fn floor(&self) -> impl Iterator<Item = Seen> {
        let ((left, top), (wide, high)) = (self.first, self.tiles);
        let lines = top - 1..=top + high;
        lines.flat_map(move |y| {
            (left - 1..=left + wide).map(move |x| Seen { what: What::Object(FLOOR), at: (x as f32, y as f32) })
        })
    }
}

impl SpellPreview {
    /// The scene of a spell, from its beginning. The one that is already there goes on.
    pub fn show(&mut self, spell: u16, preview: &Preview) {
        if self.scene.as_ref().is_none_or(|scene| scene.spell != spell) {
            self.hide();
            self.scene = Some(Scene::new(spell, preview, Instant::now()));
        }
    }

    pub fn hide(&mut self) {
        *self = Self::default();
    }

    /// Keeps a sprite, if it asked for it.
    pub fn hear(&mut self, id: u32, sprite: &Sprite) -> bool {
        let is_wanted = self.wanted.remove(&id);
        if is_wanted {
            self.sprites.insert(id, sprite.clone());
        }
        is_wanted
    }

    /// Draws what changed. Returns the sprites that it needs, and in how long it changes again.
    pub fn draw(&mut self, files: &Appearances, broken: &HashSet<u32>, images: &mut Images) -> (Vec<u32>, Duration) {
        let Some(scene) = &self.scene else { return (Vec::new(), Duration::MAX) };
        let elapsed = scene.begins.elapsed().as_millis() as u64;
        let (seen, mut next) = scene.at(elapsed, |id| files.effect(id).and_then(|effect| files.lasts(effect)));
        let mut pieces = Vec::new();
        for seen in scene.floor().chain(seen) {
            next = next.min(add(seen, files, elapsed, &mut pieces).into());
        }
        let next = Duration::from_millis(next.max(1));
        let needed = pieces.iter().flat_map(|piece| [Some(piece.sprite), piece.mask]).flatten();
        let is_missing = |id: &u32| !self.sprites.contains_key(id) && !broken.contains(id);
        let missing: Vec<u32> = needed.filter(is_missing).collect::<HashSet<_>>().into_iter().collect();
        if !missing.is_empty() && self.sprites.len() + missing.len() <= MOST_SPRITES {
            self.wanted.extend(&missing);
            return (missing, next);
        }
        if pieces != self.drawn {
            let pixels = picture(&pieces, &self.sprites, scene.first, scene.tiles);
            images.draw(PICTURE, SIZE.0, SIZE.1, pixels);
            self.drawn = pieces;
        }
        (Vec::new(), next)
    }
}

/// Adds the sprites of something, and returns in how long it has others.
fn add(seen: Seen, files: &Appearances, elapsed: u64, pieces: &mut Vec<Piece>) -> u32 {
    let at = (seen.at.0 * TILE as f32, seen.at.1 * TILE as f32);
    let at = (at.0.round() as i32, at.1.round() as i32);
    let on_map = |place: f32| (MIDDLE + place as i32) as u16;
    let place = Position { x: on_map(seen.at.0), y: on_map(seen.at.1), ..Position::default() };
    let (figure, age) = match seen.what {
        What::Object(id) => (files.object(id).map(|object| Figure::item(object, place, 0, 1)), elapsed),
        What::Caster => (Figure::turned(files, CASTER.0, CASTER.1, 0, Direction::East), elapsed),
        What::Effect { id, age } => {
            let look = Look { x: place.x.into(), y: place.y.into(), ..Look::default() };
            (files.effect(id).map(|effect| Figure::new(effect, look)), age)
        }
        What::Missile { id, side } => {
            let look = Look { x: side.0.into(), y: side.1.into(), ..Look::default() };
            (files.missile(id).map(|missile| Figure::new(missile, look)), elapsed)
        }
    };
    let Some(figure) = figure else { return u32::MAX };
    // Who casts it stands still.
    let moves = if seen.what == What::Caster { None } else { files.phase(figure.thing, age) };
    let (phase, left) = moves.unwrap_or((0, u32::MAX));
    let shift = (figure.thing.shift.0.into(), figure.thing.shift.1.into());
    for look in figure.looks(phase) {
        let sprite = |look| files.sprite(figure.thing, look);
        if let Some(id) = sprite(look) {
            pieces.push(Piece { sprite: id, mask: figure.mask(look).and_then(sprite), at, shift });
        }
    }
    left
}

/// Puts the sprites together, and makes the whole as small as it has to be to be seen in the picture.
fn picture(pieces: &[Piece], sprites: &HashMap<u32, Sprite>, first: (i32, i32), tiles: (i32, i32)) -> Vec<u8> {
    let (wide, high) = ((tiles.0 + 2) * TILE, (tiles.1 + 2) * TILE);
    let pixels = vec![0; (wide * high * 4) as usize];
    let mut whole = Sprite { width: wide as u32, height: high as u32, pixels };
    let corner = ((first.0 - 1) * TILE, (first.1 - 1) * TILE);
    for piece in pieces {
        let Some(sprite) = sprites.get(&piece.sprite) else { continue };
        let place = |at: i32, corner: i32, size: u32, shift: i32| at - corner + TILE - size as i32 - shift;
        let x = place(piece.at.0, corner.0, sprite.width, piece.shift.0);
        let y = place(piece.at.1, corner.1, sprite.height, piece.shift.1);
        match piece.mask.and_then(|mask| sprites.get(&mask)) {
            Some(mask) => put_at(&mut whole, &painted(sprite, Some(mask), CASTER.1), x, y),
            None => put_at(&mut whole, sprite, x, y),
        }
    }
    let shrinks = |tiles: i32, size: u32| (tiles * TILE) as f32 / size as f32;
    shrunk(&whole, shrinks(tiles.0, SIZE.0).max(shrinks(tiles.1, SIZE.1)).max(1.0))
}

/// The middle of a picture, this many times smaller. Each point is the middle of the ones that it takes the place of.
fn shrunk(whole: &Sprite, times: f32) -> Vec<u8> {
    // For each column or line of the picture, the ones of the whole that it shows.
    let parts = |size: u32, whole: u32| -> Vec<std::ops::Range<u32>> {
        let first = (whole as f32 - size as f32 * times) / 2.0;
        let part = |at: u32| {
            let start = (first + at as f32 * times).floor();
            let end = (start + times.round()).clamp(0.0, whole as f32);
            start.max(0.0) as u32..end as u32
        };
        (0..size).map(part).collect()
    };
    let (columns, lines) = (parts(SIZE.0, whole.width), parts(SIZE.1, whole.height));
    let mut pixels = Vec::with_capacity((SIZE.0 * SIZE.1 * 4) as usize);
    for line in &lines {
        for column in &columns {
            let (mut sum, mut weight, mut count) = ([0_u32; 3], 0_u32, 0_u32);
            for y in line.clone() {
                let start = (y * whole.width + column.start) as usize * 4;
                let end = (y * whole.width + column.end) as usize * 4;
                let found = whole.pixels.get(start..end).unwrap_or_default();
                for [red, green, blue, alpha] in found.as_chunks::<4>().0 {
                    let alpha = u32::from(*alpha);
                    count += 1;
                    weight += alpha;
                    for (sum, color) in sum.iter_mut().zip([red, green, blue]) {
                        *sum += u32::from(*color) * alpha;
                    }
                }
            }
            pixels.extend(sum.map(|sum| sum.checked_div(weight).unwrap_or(0) as u8));
            pixels.push(weight.checked_div(count).unwrap_or(0) as u8);
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene(steps: Vec<(u32, Vec<Deed>)>) -> Scene {
        let first = vec![Deed::Target { at: (2, 0) }];
        Scene::new(1, &Preview { range: 0, first, steps }, Instant::now())
    }

    #[test]
    fn everything_happens_at_its_moment_and_begins_again() {
        let put = Deed::Put { id: 7, at: (1, 1) };
        let scene = scene(vec![
            (0, vec![Deed::Missile { id: 3, at: (2, 0) }, Deed::Effect { id: 4, at: (2, -1) }, put]),
            (500, vec![Deed::Clear { id: 7, at: (1, 1) }]),
        ]);
        assert_eq!((scene.first, scene.tiles, scene.lasts()), ((0, -1), (3, 3), 3500));
        let at = |elapsed| scene.at(elapsed, |_| Some(2700));
        let kinds = |elapsed| at(elapsed).0.into_iter().map(|seen| seen.what).collect::<Vec<_>>();
        assert_eq!(kinds(0), [What::Caster, What::Object(TARGET)]);
        assert_eq!(at(400).1, 600);
        let (seen, next) = at(1150);
        let (effect, missile) = (What::Effect { id: 4, age: 150 }, What::Missile { id: 3, side: (2, 1) });
        let whats: Vec<_> = seen.iter().map(|seen| seen.what).collect();
        assert_eq!(whats, [What::Caster, What::Object(TARGET), What::Object(7), effect, missile]);
        assert_eq!((seen.last().unwrap().at, next), ((1.0, 0.0), u64::from(FRAME)));
        // The object is gone, and the effect goes on after the scene began again.
        assert_eq!(kinds(1600).len(), 3);
        assert_eq!(kinds(3600), [What::Caster, What::Object(TARGET), What::Effect { id: 4, age: 2600 }]);
        assert_eq!(kinds(3800).len(), 2);
    }

    #[test]
    fn the_whole_scene_is_in_the_middle_of_the_picture() {
        let sprites = HashMap::from([(1, Sprite { width: 32, height: 32, pixels: [200, 100, 50, 255].repeat(1024) })]);
        let piece = |x, y| Piece { sprite: 1, mask: None, at: (x * 32, y * 32), shift: (0, 0) };
        let seen = |pixels: &[u8], x: u32, y: u32| pixels[((y * SIZE.0 + x) * 4 + 3) as usize] > 0;
        // One tile, with room for it: 32 pixels in the middle of 465 and of 195.
        let pixels = picture(&[piece(0, 0)], &sprites, (0, 0), (1, 1));
        assert_eq!(pixels.len() as u32, SIZE.0 * SIZE.1 * 4);
        let line: Vec<_> = (0..SIZE.0).filter(|x| seen(&pixels, *x, 97)).collect();
        assert_eq!((line.len(), line[0]), (32, 217));
        // Thirteen tiles high do not fit: each one takes the thirteenth part.
        let pieces: Vec<_> = (0..13).map(|y| piece(0, y)).collect();
        let pixels = picture(&pieces, &sprites, (0, 0), (13, 13));
        assert!((0..SIZE.1).all(|y| (0..SIZE.0).any(|x| seen(&pixels, x, y))));
    }
}
