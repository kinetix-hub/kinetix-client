// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! How much light there is on each tile that is seen: the one of the day, the shade of roofs and clouds, and the lamps
//! and creatures of every floor. One color for each tile, as in the official client.

use kinetix_assets::{Appearances, Flags};
use kinetix_core::{FLOORS, GROUND_FLOOR, Position, light_color};
use kinetix_render::{LightMap, Point};

use crate::options::{Choices, Light};

use super::land::{Contents, Land};
use super::{COLUMNS, LINES, TILE, passing};

/// One tile more to each side of the screen, because the light goes softly from tile to tile, and one for the pixels
/// the camera has moved.
const WIDE: i32 = COLUMNS + 3;
const TALL: i32 = LINES + 3;
const TILES: usize = (WIDE * TALL) as usize;

/// The most of the light that there is even where there is none, of 255.
const MOST_AMBIENT: f32 = 127.0;
/// The rest of what the ambient light paints, on the surface and underground.
const AMBIENT_COLORS: [[f32; 3]; 2] = [[200.0, 200.0, 255.0], [255.0; 3]];
/// Tiles from the edge of a light in which it fades.
const FADES_IN: f32 = 5.0;
/// Clouds are slow, so the picture is not made again for them more than this. Milliseconds.
const CLOUDS_MOVE: u32 = 100;
/// The light of the day goes from one to the other one step at a time. Milliseconds.
// ASSUMED(15.40): the official client does the same; the time was not found, and the server says the new light each ten
// seconds.
const DAY_MOVES: u64 = 10_000 / 255;

type Rgb = [f32; 3];

/// A part of the picture, from the camera.
#[derive(Clone, Copy)]
pub struct Seen {
    /// Top left corner, in pixels of the world.
    pub corner: (i32, i32),
    pub camera: Position,
    pub highest: u8,
    pub deepest: u8,
}

struct Lamp {
    /// Pixels from the first tile of the map.
    at: (f32, f32),
    /// Tiles that it reaches.
    reach: f32,
    color: [u8; 3],
}

/// Keeps what is used again from one frame to the other.
pub struct Lights {
    /// What the player chose.
    pub look: Light,
    day: Day,
    tiles: Vec<Rgb>,
    /// The floor that is seen on each tile.
    tops: Vec<u8>,
    lamps: Vec<Lamp>,
    roofs: Roofs,
    contents: Contents,
}

impl Default for Lights {
    fn default() -> Self {
        Self {
            look: Choices::default().light,
            day: Day::default(),
            tiles: Vec::new(),
            tops: Vec::new(),
            lamps: Vec::new(),
            roofs: Roofs::default(),
            contents: Contents::default(),
        }
    }
}

impl Lights {
    /// Roofs are only looked at again when the land changes.
    pub fn land_changed(&mut self) {
        self.roofs.forget();
    }

    /// Fills the map of light. Returns in how many milliseconds it changes by itself.
    pub fn fill(&mut self, map: &mut LightMap, land: &dyn Land, files: &Appearances, seen: Seen, now: u64) -> u32 {
        let first = (seen.corner.0.div_euclid(TILE) - 1, seen.corner.1.div_euclid(TILE) - 1);
        let day = self.day.at(land.daylight(), now);
        let Light { ambient, floors: between_floors, clouds: under_clouds, .. } = self.look;
        let surface = with_ambient(day, AMBIENT_COLORS[0], ambient);
        let is_outside = seen.camera.z <= GROUND_FLOOR;
        let base = if is_outside { surface } else { with_ambient([0.0; 3], AMBIENT_COLORS[1], ambient) };
        self.tiles.clear();
        self.tiles.resize(TILES, base);
        self.tops.clear();
        self.tops.resize(TILES, FLOORS);
        for z in (seen.highest..=seen.deepest).rev() {
            if z == seen.camera.z {
                self.tiles.iter_mut().flatten().for_each(|channel| *channel *= between_floors);
            }
            let above = i32::from(seen.camera.z) - i32::from(z);
            for index in 0..TILES {
                let (column, line) = (index as i32 % WIDE, index as i32 / WIDE);
                let place = (first.0 + column + above, first.1 + line + above);
                let (Ok(x), Ok(y)) = (u16::try_from(place.0), u16::try_from(place.1)) else { continue };
                let at = Position { x, y, z };
                let ground = self.read(land, files, at, (column, line));
                let (Some(color), Some(top)) = (self.tiles.get_mut(index), self.tops.get_mut(index)) else { continue };
                if ground.is_full {
                    let below = color.map(|channel| channel * between_floors);
                    let step = i32::from(ground.is_solid);
                    let shade = match at.moved(step, step, 0).unwrap_or(at) {
                        _ if !is_outside => 1.0,
                        sky if self.roofs.over(sky, land, files, &mut self.contents) => under_clouds * under_clouds,
                        _ => cloud(f32::from(x), f32::from(y), now, under_clouds),
                    };
                    *color = base.map(|channel| channel * shade);
                    *top = z;
                    if ground.is_translucent {
                        *color = brightest(*color, below);
                    }
                }
                // The first floor underground gets the day through the holes of the surface that have a glass.
                if z == GROUND_FLOOR + 1 && !is_outside && ground.is_under_glass {
                    *color = surface;
                }
            }
            for missile in land.missiles().iter().filter(|missile| missile.floor == z) {
                if let Some((reach, color)) = files.missile(missile.missile).map(|look| look.light)
                    && reach > 0
                {
                    let at = passing::lamp(missile, (first.0 + above, first.1 + above));
                    self.lamps.push(Lamp { at, reach: reach.into(), color: light_color(color) });
                }
            }
            for lamp in self.lamps.drain(..) {
                lamp.shine(&mut self.tiles, &self.tops, z, between_floors);
            }
        }
        map.columns = WIDE as u32;
        map.tile = TILE as f32;
        map.corner = Point { x: (first.0 * TILE - seen.corner.0) as f32, y: (first.1 * TILE - seen.corner.1) as f32 };
        map.colors.clear();
        map.colors.extend(self.tiles.iter().map(|&[red, green, blue]| [red as u8, green as u8, blue as u8, 255]));
        if is_outside { CLOUDS_MOVE } else { u32::MAX }
    }

    /// Looks at a tile and keeps its lamps.
    fn read(&mut self, land: &dyn Land, files: &Appearances, at: Position, (column, line): (i32, i32)) -> Ground {
        self.contents.clear();
        land.read(at, &mut self.contents);
        let mut ground = Ground::default();
        let place = ((column * TILE) as f32, (line * TILE) as f32);
        let mut lamp = |(level, color): (u8, [u8; 3]), offset: (f32, f32)| {
            if level > 0 {
                let at = (place.0 + offset.0, place.1 + offset.1);
                self.lamps.push(Lamp { at, reach: level.into(), color });
            }
        };
        for object in self.contents.items.iter().filter_map(|item| files.object(item.id)) {
            ground.is_full |= object.flags.has(Flags::FULL_GROUND);
            ground.is_translucent |= object.flags.has(Flags::TRANSLUCENT);
            ground.is_solid |= is_solid(object.flags);
            lamp((object.light.0, light_color(object.light.1)), (0.0, 0.0));
        }
        for passing in self.contents.effects.iter().filter(|passing| passing.age.is_some()) {
            if let Some(look) = files.effect(passing.effect) {
                lamp((look.light.0, light_color(look.light.1)), (0.0, 0.0));
            }
        }
        for creature in &self.contents.creatures {
            let (level, color) = creature.light;
            // The player is never in the dark.
            let light = if creature.is_own && level < 2 { (2, [255; 3]) } else { (level, light_color(color)) };
            lamp(light, creature.offset);
        }
        if at.z == GROUND_FLOOR + 1 {
            self.contents.clear();
            land.read(Position { z: GROUND_FLOOR, ..at }, &mut self.contents);
            let mut above = self.contents.items.iter().filter_map(|item| files.object(item.id));
            ground.is_under_glass = above.any(|object| object.flags.has(Flags::TRANSLUCENT));
        }
        ground
    }
}

#[derive(Default)]
struct Ground {
    /// Nothing of the floor below is seen.
    is_full: bool,
    is_translucent: bool,
    /// A wall: it is outside when the tile past its corner is.
    is_solid: bool,
    is_under_glass: bool,
}

fn is_solid(flags: Flags) -> bool {
    let stays = flags.has(Flags::BLOCKS_WAY) && flags.has(Flags::FIXED);
    flags.has(Flags::BLOCKS_SIGHT) || flags.has(Flags::BOTTOM) && stays
}

impl Lamp {
    /// Full near it, fading in the last tiles. Lights do not add up: the strongest of each color stays.
    fn shine(&self, tiles: &mut [Rgb], tops: &[u8], floor: u8, between_floors: f32) {
        let radius = self.reach * TILE as f32;
        let color = self.color.map(f32::from);
        // Only the lines and columns it reaches.
        let near = |at: f32, end: i32| {
            let first = ((at - radius) / TILE as f32).ceil().max(0.0) as usize;
            first..((at + radius) / TILE as f32 + 1.0).clamp(0.0, end as f32) as usize
        };
        for line in near(self.at.1, TALL) {
            for column in near(self.at.0, WIDE) {
                let index = line * WIDE as usize + column;
                let (Some(tile), Some(&top)) = (tiles.get_mut(index), tops.get(index)) else { continue };
                let across = (column as i32 * TILE) as f32 - self.at.0;
                let down = (line as i32 * TILE) as f32 - self.at.1;
                let left = (radius - across.hypot(down)) / TILE as f32;
                if left <= 0.0 {
                    continue;
                }
                // ASSUMED(15.40): the official client also weakens the light on some tiles; the rule for which ones was
                // read as those where another floor is seen.
                let through = if top == floor { 1.0 } else { between_floors };
                let strength = (left / FADES_IN).min(1.0) * through;
                *tile = brightest(*tile, color.map(|channel| channel * strength));
            }
        }
    }
}

fn brightest(one: Rgb, other: Rgb) -> Rgb {
    std::array::from_fn(|channel| {
        one.get(channel).copied().unwrap_or(0.0).max(other.get(channel).copied().unwrap_or(0.0))
    })
}

/// The darker it is, the more the ambient light is seen.
fn with_ambient(color: Rgb, ambient: Rgb, strength: f32) -> Rgb {
    let part = (MOST_AMBIENT * strength).floor() * (255.0 - color[0]) / 255.0;
    let mut lit = color;
    for (channel, more) in lit.iter_mut().zip(ambient) {
        *channel = (*channel + more * part / 255.0).min(255.0);
    }
    lit
}

/// What is left of the light under the clouds: three waves that go over the map, each with its size, way and weight.
fn cloud(x: f32, y: f32, now: u64, under: f32) -> f32 {
    /// Milliseconds of a turn, tiles across and down, and weight.
    const WAVES: [(u64, f32, f32, f32); 3] =
        [(15_500, 0.5, 1.0, 0.25), (21_500, 0.25, -0.25, 0.5), (33_500, 0.125, 0.25, 1.0)];
    /// When all of them are again where they were.
    const AGAIN: u64 = 44_655_500;
    let now = now % AGAIN;
    let seconds = now as f32 / 1000.0;
    let x = x + seconds * 0.5 - seconds / 0.95;
    let y = y + (seconds / 120.0).sin() * 120.0 - seconds / 10.0;
    let waves = WAVES.iter().map(|&(turn, across, down, weight)| {
        let angle = (now % turn) as f32 / turn as f32 * std::f32::consts::TAU;
        (x * across + angle + y * down).sin() * weight
    });
    let shade = (waves.sum::<f32>() * 1.5).clamp(-1.0, 0.0);
    1.0 + shade * (1.0 - under)
}

/// The light of the world, which never jumps.
#[derive(Default)]
struct Day {
    /// Level, red, green and blue. `None` until the server says it for the first time.
    shown: Option<[u8; 4]>,
    since: u64,
}

impl Day {
    fn at(&mut self, (level, color): (u8, u8), now: u64) -> Rgb {
        let [red, green, blue] = light_color(color);
        let wanted = [level, red, green, blue];
        let shown = self.shown.get_or_insert(wanted);
        let steps = now.saturating_sub(self.since) / DAY_MOVES;
        self.since = if *shown == wanted { now } else { self.since + steps * DAY_MOVES };
        for (shown, wanted) in shown.iter_mut().zip(wanted) {
            let step = steps.min(u64::from(shown.abs_diff(wanted))) as u8;
            *shown = if *shown < wanted { *shown + step } else { *shown - step };
        }
        let [level, red, green, blue] = shown.map(f32::from);
        [red, green, blue].map(|channel| channel * level / 255.0)
    }
}

/// The highest floor that covers each column of tiles. Kept until the land changes, so that not every tile has to look at
/// the sky in every frame.
struct Roofs {
    /// Column, line and floor. Each column has only one place, which it shares with others that are far away.
    known: Vec<Option<(u16, u16, u8)>>,
}

impl Default for Roofs {
    fn default() -> Self {
        Self { known: vec![None; usize::from(Self::SIDE).pow(2)] }
    }
}

impl Roofs {
    /// More than what is seen at once, with the floors that are moved to the side.
    const SIDE: u16 = 64;

    fn forget(&mut self) {
        self.known.fill(None);
    }

    /// Whether something covers this tile.
    fn over(&mut self, at: Position, land: &dyn Land, files: &Appearances, contents: &mut Contents) -> bool {
        let index = usize::from(at.y % Self::SIDE) * usize::from(Self::SIDE) + usize::from(at.x % Self::SIDE);
        let Some(known) = self.known.get_mut(index) else { return false };
        if let Some((x, y, highest)) = *known
            && (x, y) == (at.x, at.y)
        {
            return highest < at.z;
        }
        let covers = |z: &u8| {
            contents.clear();
            land.read(Position { z: *z, ..at }, contents);
            covers(files, contents)
        };
        let highest = (0..GROUND_FLOOR).find(covers).unwrap_or(FLOORS);
        *known = Some((at.x, at.y, highest));
        highest < at.z
    }
}

/// Whether a tile hides the sky from the ones below: a ground or a wall, unless it is of glass.
fn covers(files: &Appearances, contents: &Contents) -> bool {
    let mut covers = false;
    for object in contents.items.iter().filter_map(|item| files.object(item.id)) {
        let flags = object.flags;
        if flags.has(Flags::TRANSLUCENT) {
            return false;
        }
        covers |= flags.has(Flags::GROUND) || flags.has(Flags::BOTTOM) && flags.has(Flags::BLOCKS_SIGHT);
    }
    covers
}

#[cfg(test)]
mod tests;
