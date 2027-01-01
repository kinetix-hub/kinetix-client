// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The items that are seen in the windows. Their sprites are opened in another thread, apart from the ones of the map.

mod remote;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use kinetix_assets::{Appearances, Sprite, SpriteLoader};
use kinetix_core::{Position, outfit_color};
use kinetix_render::{ImageId, Images};
use kinetix_ui::{Look, Things};

use crate::map::Figure;
use remote::Remote;

/// The next look at what was asked for.
const LOADING: Duration = Duration::from_millis(15);
/// The same for what comes from another computer.
const DOWNLOADING: Duration = Duration::from_millis(100);
/// Pieces of creatures that wait for the others, and creatures that are known by a number.
const MOST_PIECES: usize = 256;
const MOST_LOOKS: usize = 1024;
/// The largest that is kept for the windows.
const PICTURE: u32 = 32;
/// Far from the numbers of the sprites of the files.
const FIRST_LOOK: u32 = 0x8000_0000;

pub struct ItemPictures {
    files: Rc<Appearances>,
    loader: SpriteLoader,
    /// Sprites that were not there when they were painted.
    wanted: Vec<u32>,
    /// The ones that will never be there.
    broken: HashSet<u32>,
    start: Instant,
    is_loading: bool,
    /// The number of the picture of each creature.
    looks: HashMap<Look, u32>,
    last_look: u32,
    /// Sprites to be put together, and the ones that are already here.
    pieces_wanted: HashSet<u32>,
    pieces: HashMap<u32, Sprite>,
    /// What does not come with the game.
    pub remote: Remote,
    /// When one of them changes.
    next: Option<Instant>,
}

impl ItemPictures {
    /// Opens the same files that the map has.
    pub fn open(files: Rc<Appearances>, map: &SpriteLoader) -> Result<Self> {
        let loader = map.beside().context("the thread of the pictures did not start")?;
        Ok(Self {
            files,
            loader,
            wanted: Vec::new(),
            broken: HashSet::new(),
            start: Instant::now(),
            is_loading: false,
            looks: HashMap::new(),
            last_look: 0,
            pieces_wanted: HashSet::new(),
            pieces: HashMap::new(),
            remote: Remote::default(),
            next: None,
        })
    }

    /// Before everything is painted again: keeps what is ready.
    pub fn begin(&mut self, images: &mut Images) {
        while let Some(loaded) = self.loader.take() {
            match loaded.sprite {
                Ok(sprite) if self.pieces_wanted.remove(&loaded.id) => {
                    if self.pieces.len() >= MOST_PIECES {
                        self.pieces.clear();
                    }
                    self.pieces.insert(loaded.id, sprite);
                }
                // What does not fit is asked again when it is seen again.
                Ok(sprite) => {
                    images.keep_picture(loaded.id, sprite.width, sprite.height, sprite.pixels);
                }
                Err(error) => {
                    self.broken.insert(loaded.id);
                    eprintln!("{error}");
                }
            }
        }
        self.remote.begin();
        self.next = None;
    }

    /// After it: asks for what is missing.
    pub fn finish(&mut self) {
        self.is_loading = !self.wanted.is_empty();
        if self.is_loading {
            self.loader.ask(&mut self.wanted);
            self.next = Some(Instant::now() + LOADING);
        }
        if self.remote.is_waiting {
            let soon = Instant::now() + DOWNLOADING;
            self.next = Some(self.next.map_or(soon, |next| next.min(soon)));
        }
    }

    /// Whether something that is on the screen is still missing.
    pub fn is_loading(&self) -> bool {
        self.is_loading
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.next
    }
}

impl Things for ItemPictures {
    fn picture(&mut self, images: &mut Images, id: u16, amount: u16) -> Option<ImageId> {
        let object = self.files.object(id)?;
        // ASSUMED(15.40): what changes with the place on the map is seen as in its first tile.
        let figure = Figure::item(object, Position::default(), 0, amount.min(u8::MAX.into()) as u8);
        let now = Instant::now();
        let mut shown = 0;
        if let Some((phase, left)) = self.files.phase(object, (now - self.start).as_millis() as u64) {
            let change = now + Duration::from_millis(left.into());
            self.next = Some(self.next.map_or(change, |next| next.min(change)));
            shown = phase;
        }
        let phases = u32::from(object.phases).max(1);
        // Until a phase is ready the one before it stays, so that nothing blinks.
        for back in 0..phases {
            let sprite = figure.sprites(&self.files, (shown + phases - back) % phases).next()?;
            if let Some(image) = images.picture(sprite) {
                return Some(image);
            }
            if back == 0 && !self.broken.contains(&sprite) {
                self.wanted.push(sprite);
            }
        }
        None
    }

    fn creature(&mut self, images: &mut Images, look: Look) -> Option<ImageId> {
        let key = self.looks.get(&look).copied().unwrap_or_else(|| {
            if self.looks.len() >= MOST_LOOKS {
                self.looks.clear();
            }
            self.last_look = (self.last_look + 1) % FIRST_LOOK;
            self.looks.insert(look, FIRST_LOOK + self.last_look);
            FIRST_LOOK + self.last_look
        });
        if let Some(image) = images.picture(key) {
            return Some(image);
        }
        let files = self.files.clone();
        let figure = Figure::front(&files, look.outfit, look.colors, look.addons)?;
        let mut is_whole = true;
        for sprite in figure.sprites(&files, 0).filter(|sprite| !self.broken.contains(sprite)) {
            if !self.pieces.contains_key(&sprite) {
                self.pieces_wanted.insert(sprite);
                self.wanted.push(sprite);
                is_whole = false;
            }
        }
        if !is_whole {
            return None;
        }
        let mut whole: Option<Sprite> = None;
        for look in figure.looks(0) {
            let piece = |look| files.sprite(figure.thing, look).and_then(|sprite| self.pieces.get(&sprite));
            let Some(piece_of) = piece(look) else { continue };
            let mask = figure.mask(look).and_then(piece);
            let painted = painted(piece_of, mask, figure.colors.unwrap_or_default());
            match &mut whole {
                Some(whole) => put_over(whole, &painted),
                None => whole = Some(painted),
            }
        }
        let whole = whole?;
        let whole = look.quarter.map_or_else(|| fitted(&whole), |quarter| part(&whole, quarter.into()));
        images.keep_picture(key, whole.width, whole.height, whole.pixels)
    }

    fn remote(&mut self, images: &mut Images, name: &str) -> Option<ImageId> {
        self.remote.picture(images, name)
    }
}

/// Yellow, red, green and blue of the mask become the four colors.
fn painted(piece: &Sprite, mask: Option<&Sprite>, colors: [u8; 4]) -> Sprite {
    let mut pixels = piece.pixels.clone();
    if let Some(mask) = mask.filter(|mask| mask.pixels.len() == pixels.len()) {
        let [head, body, legs, feet] = colors.map(outfit_color);
        for (pixel, mask) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(mask.pixels.as_chunks::<4>().0) {
            let paint = match mask.map(|channel| channel > 127) {
                [true, true, false, _] => head,
                [true, false, false, _] => body,
                [false, true, false, _] => legs,
                [false, false, true, _] => feet,
                _ => continue,
            };
            for (channel, paint) in pixel.iter_mut().zip(paint) {
                *channel = (u16::from(*channel) * u16::from(paint) / 255) as u8;
            }
        }
    }
    Sprite { width: piece.width, height: piece.height, pixels }
}

/// Only what is seen, in a square no larger than a picture. Everyone stands in the last corner of its sprite.
// ASSUMED(15.40): the square around what is seen is the one that the official client makes fit.
fn fitted(whole: &Sprite) -> Sprite {
    let alpha = |x: u32, y: u32| whole.pixels.get(((y * whole.width + x) * 4 + 3) as usize).copied().unwrap_or(0);
    let is_seen = |&(x, y): &(u32, u32)| alpha(x, y) > 0;
    let all = (0..whole.height).flat_map(|y| (0..whole.width).map(move |x| (x, y)));
    let seen: Vec<_> = all.filter(is_seen).collect();
    let bounds = |of: fn(&(u32, u32)) -> u32| {
        let ends = (seen.iter().map(of).min(), seen.iter().map(of).max());
        ends.0.zip(ends.1).unwrap_or((0, 0))
    };
    let ((left, right), (top, bottom)) = (bounds(|at| at.0), bounds(|at| at.1));
    let side = (right - left + 1).max(bottom - top + 1);
    let size = side.min(PICTURE);
    // In the middle of the square, which may be larger than the sprite.
    let start = |first: u32, last: u32| i64::from(first) - i64::from((side - (last - first + 1)) / 2);
    let (x0, y0) = (start(left, right), start(top, bottom));
    let pixel = |x: i64, y: i64| {
        let (x, y) = (u32::try_from(x + x0).ok()?, u32::try_from(y + y0).ok()?);
        let place = ((y * whole.width + x) * 4) as usize;
        whole.pixels.get(place..place + 4).filter(|_| x < whole.width).and_then(|pixel| pixel.first_chunk::<4>())
    };
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    // Each point is the middle of the ones that it takes the place of, and what is clear does not darken it.
    let part = |at: u32| i64::from(at * side / size)..i64::from(((at + 1) * side).div_ceil(size));
    for y in 0..size {
        for x in 0..size {
            let (mut sum, mut weight, mut count) = ([0_u32; 3], 0_u32, 0_u32);
            for (x, y) in part(y).flat_map(|y| part(x).map(move |x| (x, y))) {
                count += 1;
                if let Some(&[red, green, blue, alpha]) = pixel(x, y) {
                    weight += u32::from(alpha);
                    for (sum, color) in sum.iter_mut().zip([red, green, blue]) {
                        *sum += u32::from(color) * u32::from(alpha);
                    }
                }
            }
            pixels.extend(sum.map(|sum| sum.checked_div(weight).unwrap_or(0) as u8));
            pixels.push(weight.checked_div(count).unwrap_or(0) as u8);
        }
    }
    Sprite { width: size, height: size, pixels }
}

/// One quarter of a tile and what is around it, where everyone stands in the last corner.
fn part(whole: &Sprite, quarter: u32) -> Sprite {
    let mut pixels = Vec::with_capacity((PICTURE * PICTURE * 4) as usize);
    for place in 0..PICTURE * PICTURE {
        let (x, y) = (quarter % 2 * PICTURE + place % PICTURE, quarter / 2 * PICTURE + place / PICTURE);
        let from = |at: u32, size: u32| (at + size).checked_sub(2 * PICTURE).filter(|at| *at < size);
        let at = from(x, whole.width).zip(from(y, whole.height)).map(|(x, y)| ((y * whole.width + x) * 4) as usize);
        let pixel = at.and_then(|at| whole.pixels.get(at..at + 4)).and_then(|pixel| pixel.first_chunk::<4>());
        pixels.extend(pixel.copied().unwrap_or_default());
    }
    Sprite { width: PICTURE, height: PICTURE, pixels }
}

/// Of the same size, as all the pieces of an outfit are.
fn put_over(below: &mut Sprite, over: &Sprite) {
    if below.pixels.len() == over.pixels.len() {
        for (below, over) in below.pixels.as_chunks_mut::<4>().0.iter_mut().zip(over.pixels.as_chunks::<4>().0) {
            if over[3] > 127 {
                *below = *over;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn someone_whole_stands_in_the_last_corner() {
        let whole = Sprite { width: 32, height: 32, pixels: [9, 8, 7, 255].repeat(32 * 32) };
        assert!((0..3).all(|quarter| part(&whole, quarter).pixels.iter().all(|channel| *channel == 0)));
        assert_eq!(part(&whole, 3).pixels, whole.pixels);
        let mut large = Sprite { width: 64, height: 64, pixels: vec![0; 64 * 64 * 4] };
        large.pixels[(32 * 64 + 1) * 4] = 5;
        assert_eq!(part(&large, 2).pixels[4], 5);
    }

    #[test]
    fn the_mask_says_where_the_colors_of_a_creature_go() {
        let sprite = |pixels: &[[u8; 4]]| Sprite { width: 4, height: 1, pixels: pixels.concat() };
        let gray = [200, 200, 200, 255];
        let mask = sprite(&[[255, 255, 0, 255], [255, 0, 0, 255], [0, 0, 255, 255], [0; 4]]);
        let mut body = painted(&sprite(&[gray; 4]), Some(&mask), [94, 0, 0, 86]);
        let red = outfit_color(94);
        assert_eq!(body.pixels[0], (u16::from(red[0]) * 200 / 255) as u8);
        assert_eq!(body.pixels[12..], gray, "what the mask does not have stays");
        put_over(&mut body, &sprite(&[[1, 2, 3, 255], [0; 4], [0; 4], [0; 4]]));
        assert_eq!(body.pixels[..4], [1, 2, 3, 255]);
        assert_ne!(body.pixels[4..8], [0; 4]);
    }

    #[test]
    fn who_is_small_or_large_fits_in_the_same_place() {
        // As the official sprites: what is seen is in the last corner.
        let sprite = |side: u32, least: u32| {
            let pixel = |at: u32| if at % side >= least && at / side >= least { [90, 90, 90, 255] } else { [0; 4] };
            Sprite { width: side, height: side, pixels: (0..side * side).flat_map(pixel).collect() }
        };
        let small = fitted(&sprite(64, 44));
        assert_eq!((small.width, small.height), (20, 20));
        assert!(small.pixels.as_chunks::<4>().0.iter().all(|&pixel| pixel == [90, 90, 90, 255]));
        let large = fitted(&sprite(64, 16));
        assert_eq!((large.width, large.pixels[..4].to_vec()), (32, vec![90, 90, 90, 255]));
        let empty = fitted(&sprite(32, 32));
        assert_eq!((empty.width, empty.pixels), (1, vec![0; 4]));
    }
}
