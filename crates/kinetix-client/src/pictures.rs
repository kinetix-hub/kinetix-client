// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The items that are seen in the windows. Their sprites are opened in another thread, apart from the ones of the map.

pub mod figures;
pub mod home;
mod pieces;
pub mod preview;
mod remote;

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use kinetix_assets::{Appearances, Sprite, SpriteLoader};
use kinetix_core::{Position, outfit_color};
use kinetix_render::{ImageId, Images};
use kinetix_ui::{Look, Things, Worth};

use crate::map::Figure;
use crate::options::LootColor;
use crate::prices::Prices;
use figures::Figures;
use home::HousePicture;
use preview::SpellPreview;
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

/// What says how much a thing is worth, by its grade.
const FRAMES: [&str; 5] = [
    "components/item-slot/worth-frame-1.png",
    "components/item-slot/worth-frame-2.png",
    "components/item-slot/worth-frame-3.png",
    "components/item-slot/worth-frame-4.png",
    "components/item-slot/worth-frame-5.png",
];
const CORNERS: [&str; 5] = [
    "components/item-slot/worth-corners-1.png",
    "components/item-slot/worth-corners-2.png",
    "components/item-slot/worth-corners-3.png",
    "components/item-slot/worth-corners-4.png",
    "components/item-slot/worth-corners-5.png",
];

pub struct ItemPictures {
    pub files: Rc<Appearances>,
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
    /// What is seen of a spell before it is cast.
    pub preview: SpellPreview,
    /// The previews of who is being dressed.
    pub figures: Figures,
    /// What is built in a house.
    pub home: HousePicture,
    /// When one of them changes.
    next: Option<Instant>,
    /// What things are worth, and how the player wants to see it.
    prices: Rc<Prices>,
    loot_color: LootColor,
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
            preview: SpellPreview::default(),
            figures: Figures::default(),
            home: HousePicture::default(),
            next: None,
            prices: Rc::default(),
            loot_color: LootColor::None,
        })
    }

    pub fn follow(&mut self, prices: &Rc<Prices>, loot_color: LootColor) {
        (self.prices, self.loot_color) = (prices.clone(), loot_color);
    }

    /// Before everything is painted again: keeps what is ready.
    pub fn begin(&mut self, images: &mut Images) {
        while let Some(loaded) = self.loader.take() {
            let is_for_preview = loaded.sprite.as_ref().is_ok_and(|sprite| {
                let in_scene = self.preview.hear(loaded.id, sprite) | self.figures.hear(loaded.id, sprite);
                self.home.hear(loaded.id, sprite) | in_scene
            });
            if is_for_preview && !self.pieces_wanted.contains(&loaded.id) {
                continue;
            }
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
        let (missing, changes) = self.preview.draw(&self.files, &self.broken, images);
        self.wanted.extend(missing);
        let (missing, turns) = self.figures.draw(&self.files, &self.broken, images);
        self.wanted.extend(missing);
        self.wanted.extend(self.home.draw(&self.files, &self.broken, images));
        self.next = Instant::now().checked_add(changes.min(turns));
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
        let place = Place::of(&whole, figure.thing.front);
        let whole = look.quarter.map_or_else(|| fitted(&whole, place), |quarter| part(&whole, place, quarter.into()));
        images.keep_picture(key, whole.width, whole.height, whole.pixels)
    }

    fn worth(&self, id: u16) -> Option<Worth> {
        let (images, is_over) = match self.loot_color {
            LootColor::None => return None,
            LootColor::Frames => (&FRAMES, false),
            LootColor::Corners => (&CORNERS, true),
        };
        let image = images.get(self.prices.grade(id).checked_sub(1)?)?;
        Some(Worth { image, is_over })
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

/// The part of a sprite where its creature is: left, top, width and height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

impl Place {
    /// The official client puts this part in the middle of where a creature is shown. When the files do not tell it, or
    /// tell something that cannot be, it is what is seen of the creature.
    fn of(whole: &Sprite, told: [u16; 4]) -> Self {
        let [x, y, width, height] = told.map(u32::from);
        if width > 0 && height > 0 && x + width <= whole.width && y + height <= whole.height {
            return Self { x, y, width, height };
        }
        let places = 0..whole.pixels.len() as u32 / 4;
        let is_seen = |place: &u32| whole.pixels.get(*place as usize * 4 + 3).is_some_and(|alpha| *alpha > 0);
        let seen: Vec<_> = places.filter(is_seen).map(|place| (place % whole.width, place / whole.width)).collect();
        let bounds = |of: fn(&(u32, u32)) -> u32| {
            let ends = (seen.iter().map(of).min(), seen.iter().map(of).max());
            ends.0.zip(ends.1).unwrap_or((0, 0))
        };
        let ((left, right), (top, bottom)) = (bounds(|at| at.0), bounds(|at| at.1));
        Self { x: left, y: top, width: right - left + 1, height: bottom - top + 1 }
    }

    /// The corner of a square that has it in the middle, which may be out of the sprite.
    fn corner(self, side: u32) -> (i64, i64) {
        let start = |first: u32, size: u32| i64::from(first) - (i64::from(side) - i64::from(size)) / 2;
        (start(self.x, self.width), start(self.y, self.height))
    }
}

fn pixel(whole: &Sprite, x: i64, y: i64) -> Option<&[u8; 4]> {
    let (x, y) = (u32::try_from(x).ok().filter(|x| *x < whole.width)?, u32::try_from(y).ok()?);
    let place = ((y * whole.width + x) * 4) as usize;
    whole.pixels.get(place..place + 4)?.first_chunk()
}

/// A creature in the smallest square around it, no larger than a picture.
fn fitted(whole: &Sprite, place: Place) -> Sprite {
    let side = place.width.max(place.height);
    let size = side.min(PICTURE);
    let (x0, y0) = place.corner(side);
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    // Each point is the middle of the ones that it takes the place of, and what is clear does not darken it.
    let part = |at: u32| i64::from(at * side / size)..i64::from(((at + 1) * side).div_ceil(size));
    for y in 0..size {
        for x in 0..size {
            let (mut sum, mut weight, mut count) = ([0_u32; 3], 0_u32, 0_u32);
            for (x, y) in part(y).flat_map(|y| part(x).map(move |x| (x, y))) {
                count += 1;
                if let Some(&[red, green, blue, alpha]) = pixel(whole, x + x0, y + y0) {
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

/// One quarter of a square with two tiles in each line, where a creature stands in the middle as large as it is.
fn part(whole: &Sprite, place: Place, quarter: u32) -> Sprite {
    let (x0, y0) = place.corner(2 * PICTURE);
    let mut pixels = Vec::with_capacity((PICTURE * PICTURE * 4) as usize);
    for at in 0..PICTURE * PICTURE {
        let (x, y) = (quarter % 2 * PICTURE + at % PICTURE, quarter / 2 * PICTURE + at / PICTURE);
        pixels.extend(pixel(whole, x0 + i64::from(x), y0 + i64::from(y)).copied().unwrap_or_default());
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

/// A sprite over a larger picture, with its corner at this pixel of it.
fn put_at(below: &mut Sprite, over: &Sprite, x: i32, y: i32) {
    for (line, pixels) in (y..).zip(over.pixels.chunks_exact((over.width.max(1) * 4) as usize)) {
        for (column, pixel) in (x..).zip(pixels.as_chunks::<4>().0) {
            if !(0..below.width as i32).contains(&column) || !(0..below.height as i32).contains(&line) {
                continue;
            }
            let start = (line as u32 * below.width + column as u32) as usize * 4;
            let Some([red, green, blue, alpha]) = below.pixels.get_mut(start..start + 4) else { continue };
            let [.., opacity] = pixel.map(u32::from);
            for (below, over) in [red, green, blue].into_iter().zip(pixel) {
                *below = ((u32::from(*over) * opacity + u32::from(*below) * (255 - opacity)) / 255) as u8;
            }
            *alpha = (u32::from(*alpha)).max(opacity) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn someone_whole_stands_in_the_middle() {
        let small = Sprite { width: 32, height: 32, pixels: [9, 8, 7, 255].repeat(32 * 32) };
        let place = Place::of(&small, [0; 4]);
        assert_eq!(place, Place { x: 0, y: 0, width: 32, height: 32 });
        // A quarter of it in each picture, in the corner that is in the middle of all.
        let seen = |quarter, x: usize, y: usize| part(&small, place, quarter).pixels[(y * 32 + x) * 4 + 3] > 0;
        assert!(seen(0, 16, 16) && !seen(0, 15, 16) && seen(3, 15, 15) && !seen(3, 16, 15) && seen(1, 0, 31));
        // What the files tell counts more than what is seen, unless it cannot be.
        assert_eq!(Place::of(&small, [8, 4, 16, 20]), Place { x: 8, y: 4, width: 16, height: 20 });
        assert_eq!(Place::of(&small, [8, 4, 30, 20]), place);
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
        let fit = |sprite: &Sprite| fitted(sprite, Place::of(sprite, [0; 4]));
        let small = fit(&sprite(64, 44));
        assert_eq!((small.width, small.height), (20, 20));
        assert!(small.pixels.as_chunks::<4>().0.iter().all(|&pixel| pixel == [90, 90, 90, 255]));
        let large = fit(&sprite(64, 16));
        assert_eq!((large.width, large.pixels[..4].to_vec()), (32, vec![90, 90, 90, 255]));
        let empty = fit(&sprite(32, 32));
        assert_eq!((empty.width, empty.pixels), (1, vec![0; 4]));
    }
}
