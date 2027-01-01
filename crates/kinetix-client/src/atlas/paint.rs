// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Puts the picture of the world together: the floors one over the other, what is chosen, and the marks.

use std::path::Path;

use kinetix_assets::{Ground, Picture, WorldMap};
use kinetix_core::{GROUND_FLOOR, light_color};
use kinetix_explored::Explored;
use kinetix_render::Point;

use super::camera::Camera;
use super::pictures::Pictures;
use super::pins::{Look, Pin};
use super::zones::Zones;

pub type Color = [u8; 4];

/// Where there is no land, as the game is and with the colors of the small map.
const SEA: Color = [0x27, 0x4C, 0xA5, 255];
const DRAWN_SEA: Color = [0x33, 0x66, 0x99, 255];
const DARK: Color = [0, 0, 0, 255];
/// What is chosen gets lighter, and goes from white to this color.
const CHOSEN: [f32; 3] = [255.0, 225.0, 55.0];
/// What is on another floor is seen through.
const FAR_AWAY: u32 = 102;

/// How the world is looked at, besides where.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Manner {
    pub ground: Ground,
    /// How much darker each floor gets below the next one, from 0 to 1.
    pub separator: f64,
}

/// The world without what goes over it.
pub struct Canvas {
    width: usize,
    pixels: Vec<Color>,
}

fn mixed([red, green, blue, _]: Color, [other_red, other_green, other_blue, _]: Color, share: u32) -> Color {
    let mix = |one: u8, other: u8| ((u32::from(one) * (255 - share) + u32::from(other) * share) / 255) as u8;
    [mix(red, other_red), mix(green, other_green), mix(blue, other_blue), 255]
}

/// The pixels of a line that something has, and what part of it is in each.
fn seen(from: f64, scale: f64, size: u32, at: f64, tiles: f64) -> std::ops::Range<usize> {
    let pixel = |tile: f64| ((tile - from) * scale).ceil().clamp(0.0, size.into()) as usize;
    pixel(at)..pixel(at + tiles)
}

impl Canvas {
    pub fn new((width, height): (u32, u32)) -> Self {
        Self { width: width as usize, pixels: vec![DARK; (width * height) as usize] }
    }

    /// Paints the floors from the surface up to the one that is looked at.
    pub fn paint(&mut self, camera: &Camera, manner: Manner, world: &WorldMap, pictures: &mut Pictures) {
        let (width, height) = camera.size;
        self.pixels.fill(if manner.ground == Ground::Seen { SEA } else { DRAWN_SEA });
        let of_ground = || world.pieces.iter().filter(|piece| piece.ground == manner.ground);
        // The smallest pictures that do not have to be made larger, or the ones with more in them.
        let fits = of_ground().map(|piece| piece.density).filter(|density| f64::from(*density) <= camera.scale);
        let least = of_ground().map(|piece| piece.density).fold(f32::INFINITY, f32::min);
        let density = fits.fold(0.0, f32::max).max(least);
        pictures.begin();
        for floor in (camera.floor..=GROUND_FLOOR).rev() {
            let (x, y) = camera.corner(floor);
            for (place, piece) in world.pieces.iter().enumerate() {
                if piece.ground != manner.ground || piece.at.z != floor || piece.density != density {
                    continue;
                }
                let tiles = |pixels: u32| f64::from(pixels) / f64::from(density);
                let (left, top) = (f64::from(piece.at.x), f64::from(piece.at.y));
                let columns = seen(x, camera.scale, width, left, tiles(piece.size.0));
                let lines = seen(y, camera.scale, height, top, tiles(piece.size.1));
                if columns.is_empty() || lines.is_empty() {
                    continue;
                }
                let Some(picture) = pictures.piece(place) else { continue };
                let source = |from: f64, at: f64, pixel: usize, size: u32| {
                    let tile = from + pixel as f64 / camera.scale - at;
                    ((tile * f64::from(density)).max(0.0) as usize).min(size as usize - 1)
                };
                let sources: Vec<_> = columns.clone().map(|pixel| source(x, left, pixel, picture.width)).collect();
                for line in lines {
                    let from = source(y, top, line, picture.height) * picture.width as usize;
                    let given = picture.pixels.get(from..from + picture.width as usize).unwrap_or_default();
                    let own = self.line(line).get_mut(columns.clone()).unwrap_or_default();
                    for (pixel, source) in own.iter_mut().zip(&sources) {
                        match given.get(*source) {
                            Some(color @ [.., 255]) => *pixel = *color,
                            Some([.., 0]) | None => {}
                            Some(color) => *pixel = mixed(*pixel, *color, color[3].into()),
                        }
                    }
                }
            }
            if floor > camera.floor && manner.separator > 0.0 {
                self.darken(manner.separator);
            }
        }
    }

    /// Paints what the character saw of a floor below the surface.
    pub fn paint_explored(&mut self, camera: &Camera, explored: &Explored) {
        for line in 0..camera.size.1 {
            for (column, pixel) in self.line(line as usize).iter_mut().enumerate() {
                let at = camera.tile_at(Point { x: column as f32, y: line as f32 }, camera.floor);
                let [red, green, blue] = light_color(at.map_or(0, |at| explored.color(at)));
                *pixel = [red, green, blue, 255];
            }
        }
    }

    fn line(&mut self, line: usize) -> &mut [Color] {
        self.pixels.get_mut(line * self.width..(line + 1) * self.width).unwrap_or_default()
    }

    fn darken(&mut self, by: f64) {
        let share = (by.clamp(0.0, 1.0) * 255.0) as u32;
        self.pixels.iter_mut().for_each(|pixel| *pixel = mixed(*pixel, DARK, share));
    }

    /// The whole picture. `light` is how much what is chosen gets lighter now.
    pub fn finish(&self, chosen: &[u32], light: f32, pins: &[Pin], looks: &Looks) -> Vec<u8> {
        let mut pixels = self.pixels.clone();
        let tone = CHOSEN.map(|color| (255.0 + (color - 255.0) * light) as u8);
        let (tone, share) = ([tone[0], tone[1], tone[2], 255], (light * 255.0) as u32);
        for place in chosen {
            if let Some(pixel) = pixels.get_mut(*place as usize) {
                *pixel = mixed(*pixel, tone, share);
            }
        }
        for pin in pins {
            looks.paint(pin, &mut pixels, self.width as i32);
        }
        pixels.into_flattened()
    }
}

/// The pixels where some subareas are.
pub fn pixels_of(subareas: &[u16], camera: &Camera, zones: &Zones) -> Vec<u32> {
    let ((x, y), (width, height)) = (camera.corner(GROUND_FLOOR), camera.size);
    let mut all = Vec::new();
    for zone in subareas.iter().filter_map(|subarea| zones.of(*subarea)) {
        let columns = seen(x, camera.scale, width, zone.at.0.into(), zone.size.0.into());
        for line in seen(y, camera.scale, height, zone.at.1.into(), zone.size.1.into()) {
            let tile = |from: f64, pixel: usize| (from + pixel as f64 / camera.scale).floor() as i32;
            let of_line = columns.clone().filter(|column| zone.has((tile(x, *column), tile(y, line))));
            all.extend(of_line.map(|column| (line * width as usize + column) as u32));
        }
    }
    all
}

/// The pictures of what is marked on the map.
#[derive(Default)]
pub struct Looks(Vec<(Look, Picture)>);

impl Looks {
    /// Without one of them, what it marks is not seen.
    pub fn open(root: &Path) -> Self {
        let open = |look: Look| {
            let path = root.join("assets/images").join(look.file());
            let (width, height, pixels) = kinetix_render::read_image(&path)
                .inspect_err(|error| eprintln!("something is not marked on the map: {error}"))
                .ok()?;
            let pixels = pixels.as_chunks::<4>().0.to_vec();
            Some((look, Picture { width, height, pixels }))
        };
        Self(Look::ALL.into_iter().filter_map(open).collect())
    }

    fn of(&self, look: Look) -> Option<&Picture> {
        self.0.iter().find(|(own, _)| *own == look).map(|(_, picture)| picture)
    }

    /// The first pixel and the size of what marks something.
    pub fn place(&self, pin: &Pin) -> Option<((i32, i32), (i32, i32))> {
        let picture = self.of(pin.look)?;
        // Some have many figures side by side.
        let size = (if pin.look.has_many() { picture.height } else { picture.width } as i32, picture.height as i32);
        Some(((pin.at.0 - size.0 / 2, pin.at.1 - size.1 / 2), size))
    }

    fn paint(&self, pin: &Pin, pixels: &mut [Color], wide: i32) {
        let (Some(picture), Some(((left, top), (width, height)))) = (self.of(pin.look), self.place(pin)) else {
            return;
        };
        let high = pixels.len() as i32 / wide.max(1);
        for line in 0..height {
            for column in 0..width {
                let (x, y) = (left + column, top + line);
                if !(0..wide).contains(&x) || !(0..high).contains(&y) {
                    continue;
                }
                let source = line * picture.width as i32 + i32::from(pin.figure) * width + column;
                let given = picture.pixels.get(source as usize);
                if let Some((pixel, color)) = pixels.get_mut((y * wide + x) as usize).zip(given) {
                    let share = u32::from(color[3]) * if pin.is_far { FAR_AWAY } else { 255 } / 255;
                    *pixel = mixed(*pixel, *color, share);
                }
            }
        }
    }
}
