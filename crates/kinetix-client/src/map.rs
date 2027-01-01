// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Shows a piece of the map: what is seen from the camera, in which order and in which phase of its animation.

mod figure;
mod frames;
mod land;
mod light;
mod passing;
mod scene;
mod spots;

use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use kinetix_assets::{Appearance, Appearances, Catalog, Flags, Look, SpriteLoader};
use kinetix_core::{GROUND_FLOOR, Position, View, outfit_color};
use kinetix_render::{LightMap, Paint, Point, Rect, Size, World};

use figure::figures;
pub use figure::hook;
#[cfg(test)]
pub use figure::tests::outfits as dressed_files;
pub use figure::{Body, Figure, bodies, foot, foot_takes};
use frames::TileMark;
pub use land::Creature;
pub use land::Land;
use land::{Contents, Podium};
use light::{Lights, Seen};
pub use scene::Scene;
pub use spots::Spot;

use crate::fight::Lit;
use crate::options::Choices;
use crate::pictures::ItemPictures;
use crate::walks::rounded;

const TILE: i32 = 32;
/// Tiles seen, as in the official client.
const COLUMNS: i32 = 15;
const LINES: i32 = 11;
/// Tiles past the right and the bottom whose sprites still reach the screen.
const REACH: i32 = 3;
/// Tiles past the screen, to every side, whose sprites are opened before they are seen.
const AHEAD: i32 = 4;
pub const MOST_ELEVATION: i32 = 24;
/// The effect over corpses with something in them.
// ASSUMED(15.40): by its picture, which is the one that the OTClient uses. The server only says that there is loot.
const LOOT_SHINE: u16 = 252;
/// Layers of 16 MB with sprites on the graphics card.
const MOST_SPRITE_LAYERS: u8 = 4;
/// The next look at the list when sprites are still arriving.
const LOADING: u32 = 1;

/// Which part of a tile is drawn. Grounds of a floor come before everything else on it, so that they never cover what
/// leans over from a neighbour.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    Ground,
    Things,
}

pub struct MapView {
    appearances: Rc<Appearances>,
    loader: SpriteLoader,
    pub world: World,
    /// Pixels the camera is moved away from the one of the land.
    away: (f32, f32),
    /// Top left corner of the picture, in pixels of the world.
    corner: (i32, i32),
    /// The floor of the camera.
    floor: Option<u8>,
    contents: Contents,
    lights: Lights,
    wanted: Vec<u32>,
    next_change: u32,
    /// Where the camera was when everything around it was ready.
    ready_at: Option<Position>,
    /// Sprites whose files are bad, which are not asked for again.
    broken: HashSet<u32>,
    pub failures: u32,
    /// Sprites that should be on the screen in this frame and are not, which the player sees as a flicker.
    pub missing: u32,
    /// The highest floor that is seen now.
    pub highest: u8,
    /// The creatures around the player, from the farthest.
    pub spots: Vec<Spot>,
    spot_tiles: Vec<Position>,
    tile_mark: TileMark,
    /// The tile that has it.
    marked: Option<Position>,
    /// Whether corpses with something in them shine.
    shows_loot: bool,
}

impl MapView {
    pub fn open(catalog: Catalog, appearances: Rc<Appearances>) -> Result<Self> {
        let loader = SpriteLoader::start(catalog).context("the sprite threads did not start")?;
        let mut world = World::new((COLUMNS * TILE) as u32, (LINES * TILE) as u32, MOST_SPRITE_LAYERS);
        world.palette = std::array::from_fn(|number| outfit_color(number as u8));
        Ok(Self {
            appearances,
            loader,
            world,
            away: (0.0, 0.0),
            corner: (0, 0),
            floor: None,
            contents: Contents::default(),
            lights: Lights::default(),
            wanted: Vec::new(),
            next_change: 0,
            ready_at: None,
            broken: HashSet::new(),
            failures: 0,
            missing: 0,
            highest: 0,
            spots: Vec::new(),
            spot_tiles: Vec::new(),
            tile_mark: TileMark::default(),
            marked: None,
            shows_loot: true,
        })
    }

    /// Takes the picture of the tile under the pointer.
    pub fn open_mark(&mut self, images: &Path) {
        self.tile_mark = TileMark::open(&images.join("foundation/pointers/tile.png"));
    }

    /// Follows what the player chose about how it looks.
    pub fn follow(&mut self, choices: &Choices) {
        self.world.smoothing = choices.smoothing;
        self.lights.look = choices.light;
        self.shows_loot = choices.shows_loot;
    }

    /// The pictures of the items for the windows, from the same files.
    pub fn pictures(&self) -> Result<ItemPictures> {
        ItemPictures::open(self.appearances.clone(), &self.loader)
    }

    /// Moves the camera some pixels away from where it belongs. Parts of a pixel count, because the picture is
    /// enlarged: without them the map would jump two or three pixels of the screen at a time.
    pub fn look_at(&mut self, x: f32, y: f32) {
        self.away = (rounded(x), rounded(y));
    }

    /// Something on the land is not what it was.
    pub fn land_changed(&mut self) {
        self.ready_at = None;
        self.lights.land_changed();
    }

    /// Makes the list of the frame at this moment. Returns in how many milliseconds it changes by itself.
    pub fn prepare(&mut self, land: &dyn Land, now: u64) -> u32 {
        self.begin();
        let Some((middle, offset)) = land.camera() else {
            return self.finish();
        };
        let (x, y) = (offset.0 + self.away.0, offset.1 + self.away.1);
        self.corner = (
            (i32::from(middle.x) - COLUMNS / 2) * TILE + x.floor() as i32,
            (i32::from(middle.y) - LINES / 2) * TILE + y.floor() as i32,
        );
        self.floor = Some(middle.z);
        self.world.shift = Point { x: x - x.floor(), y: y - y.floor() };
        let camera = Position {
            x: ((self.corner.0 + TILE / 2) / TILE + COLUMNS / 2) as u16,
            y: ((self.corner.1 + TILE / 2) / TILE + LINES / 2) as u16,
            z: middle.z,
        };
        let (_, deepest) = View { center: camera }.floors();
        self.highest = self.first_floor(land, camera);
        self.marked = land.marked();
        self.light_up(now);
        for z in (self.highest..=deepest).rev() {
            for part in [Part::Ground, Part::Things] {
                self.floor(land, z, i32::from(camera.z) - i32::from(z), part, now);
            }
        }
        let seen = Seen { corner: self.corner, camera, highest: self.highest, deepest };
        let light = &mut self.world.light;
        if self.lights.look.is_shown {
            self.next_change = self.next_change.min(self.lights.fill(light, land, &self.appearances, seen, now));
        } else {
            *light = LightMap::default();
        }
        self.next_change = self.next_change.min(land.next_change().unwrap_or(u32::MAX));
        self.finish_spots(land);
        if self.ready_at != Some(camera) {
            self.look_ahead(land, camera, deepest);
        }
        self.finish()
    }

    /// Asks for what may be seen next: tiles around the screen, floors hidden by a roof and every phase of what moves.
    fn look_ahead(&mut self, land: &dyn Land, camera: Position, deepest: u8) {
        for z in Self::highest_floor(camera)..=deepest {
            let above = i32::from(camera.z) - i32::from(z);
            let left = i32::from(camera.x) - COLUMNS / 2 + above - AHEAD;
            let top = i32::from(camera.y) - LINES / 2 + above - AHEAD;
            for y in top..top + LINES + 2 * AHEAD {
                for x in left..left + COLUMNS + 2 * AHEAD {
                    let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else { continue };
                    self.want_all_of(land, Position { x, y, z });
                }
            }
        }
        self.want_missiles(land);
        self.ready_at = self.wanted.is_empty().then_some(camera);
    }

    fn want_all_of(&mut self, land: &dyn Land, at: Position) {
        self.contents.clear();
        land.read(at, &mut self.contents);
        let files = self.appearances.clone();
        let hook = hook(self.contents.items.iter().filter_map(|item| files.object(item.id)));
        let items = self.contents.items.iter();
        let objects = items.filter_map(|item| Some((files.object(item.id)?, item.amount)));
        let objects = objects.map(|(object, amount)| Figure::item(object, at, hook, amount));
        let standing = self.contents.items.iter().filter_map(|item| item.podium?.who());
        let creatures = self.contents.creatures.iter().copied().chain(standing);
        let creatures = creatures.flat_map(|creature| figures(&files, &creature, at));
        let effects = self.contents.effects.iter().filter_map(|passing| passing::effect(&files, passing, at));
        for figure in objects.chain(creatures).chain(effects).collect::<Vec<_>>() {
            self.want_phases(figure);
        }
    }

    /// Where the corner of a tile is on the screen, with the picture at `place`, and how much it is enlarged.
    pub fn find(&self, at: Position, place: Rect) -> Option<(Point, f32)> {
        let zoom = place.width / (COLUMNS * TILE) as f32;
        let above = i32::from(self.floor?) - i32::from(at.z);
        let across = i32::from(at.x) * TILE - self.corner.0 - above * TILE;
        let down = i32::from(at.y) * TILE - self.corner.1 - above * TILE;
        let shift = self.world.shift;
        Some((
            Point { x: place.x + (across as f32 - shift.x) * zoom, y: place.y + (down as f32 - shift.y) * zoom },
            zoom,
        ))
    }

    /// Whether everything around the camera was already drawn once.
    pub fn is_loaded(&self) -> bool {
        self.ready_at.is_some()
    }

    /// Waits for every sprite of the first moment, for pictures.
    pub fn finish_loading(&mut self, land: &dyn Land) {
        let start = Instant::now();
        while self.prepare(land, 0) == LOADING && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Fills the picture with objects, one in each tile, starting at one of them. For measuring.
    pub fn prepare_objects(&mut self, first: usize) -> u32 {
        self.begin();
        self.world.light = LightMap::default();
        let objects = self.appearances.objects().skip(first).take(Self::OBJECTS).copied().collect::<Vec<_>>();
        for (index, object) in (0..).zip(&objects) {
            self.sprite(
                object,
                Look::default(),
                None,
                (index % COLUMNS * TILE) as f32,
                (index / COLUMNS * TILE) as f32,
            );
        }
        self.finish()
    }

    pub const OBJECTS: usize = (COLUMNS * LINES) as usize;

    fn begin(&mut self) {
        self.world.sprites.next_frame();
        while let Some(loaded) = self.loader.take() {
            match loaded.sprite {
                // What does not fit is asked again when it is seen again.
                Ok(sprite) => {
                    self.world.sprites.insert(loaded.id, sprite.width, sprite.height, sprite.pixels);
                }
                Err(error) => {
                    self.failures += 1;
                    self.broken.insert(loaded.id);
                    eprintln!("{error}");
                }
            }
        }
        self.world.clear();
        self.next_change = u32::MAX;
        self.missing = 0;
        self.spots.clear();
        self.spot_tiles.clear();
    }

    fn finish(&mut self) -> u32 {
        self.wanted.retain(|id| !self.broken.contains(id));
        if !self.wanted.is_empty() {
            self.next_change = LOADING;
            self.loader.ask(&mut self.wanted);
        }
        self.next_change
    }

    fn floor(&mut self, land: &dyn Land, z: u8, above: i32, part: Part, now: u64) {
        // Each floor up is seen one tile further to the left and up.
        let corner = (self.corner.0 + above * TILE, self.corner.1 + above * TILE);
        let (left, top) = (corner.0.div_euclid(TILE), corner.1.div_euclid(TILE));
        // Taken out while it is read, because drawing changes the rest.
        let mut contents = std::mem::take(&mut self.contents);
        // ASSUMED(15.40): tiles are drawn line by line; the OTClient does it by diagonals.
        for y in top..top + LINES + REACH {
            for x in left..left + COLUMNS + REACH {
                let place = ((x * TILE - corner.0) as f32, (y * TILE - corner.1) as f32);
                let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else { continue };
                let at = Position { x, y, z };
                contents.clear();
                land.read(at, &mut contents);
                self.tile(&contents, at, place, part, now);
            }
        }
        self.contents = contents;
        if part == Part::Things {
            self.missiles(land, z, corner, now);
        }
    }

    fn tile(&mut self, contents: &Contents, at: Position, place: (f32, f32), part: Part, now: u64) {
        let files = self.appearances.clone();
        let hook = hook(contents.items.iter().filter_map(|item| files.object(item.id)));
        let mut elevation = 0;
        let is_ground = |flags: Flags| flags.has(Flags::GROUND) || flags.has(Flags::CLIP);
        // From the ground up: grounds and borders, what is always below, common items, creatures and what is on top.
        let layer = |flags: Flags| match flags {
            flags if is_ground(flags) => 0,
            flags if flags.has(Flags::BOTTOM) => 1,
            flags if flags.has(Flags::TOP) => 4,
            _ => 2,
        };
        for current in 0..5 {
            if current == 1 && part == Part::Things && self.marked == Some(at) {
                self.mark_tile(place, now);
            }
            if current == 3 && part == Part::Things {
                for creature in &contents.creatures {
                    self.creature(creature, at, place, elevation, now);
                }
            }
            if current == 4 && part == Part::Things {
                self.effects(&contents.effects, at, place, elevation);
            }
            for item in &contents.items {
                let Some(object) = files.object(item.id) else { continue };
                if layer(object.flags) != current {
                    continue;
                }
                // Large grounds lean over their neighbours, so they come with the other things.
                let first = current == 0 && self.is_one_tile(object);
                if first == (part == Part::Ground) {
                    let raised = if current == 4 { 0 } else { elevation };
                    self.light(item.is_lit.then_some(Lit::Pointed));
                    if item.podium.is_none_or(|podium| podium.is_seen) {
                        self.animated(Figure::item(object, at, hook, item.amount), place, raised, now);
                    }
                    self.light(None);
                    if let Some(who) = item.podium.and_then(Podium::who) {
                        self.creature(&who, at, place, raised + i32::from(object.elevation), now);
                    }
                    if let Some(shine) = files.effect(LOOT_SHINE).filter(|_| item.has_loot && self.shows_loot) {
                        self.animated(Figure::new(shine, Look::default()), place, raised, now);
                    }
                }
                elevation = (elevation + i32::from(object.elevation)).min(MOST_ELEVATION);
            }
        }
    }

    fn creature(&mut self, creature: &Creature, at: Position, place: (f32, f32), elevation: i32, now: u64) {
        let files = self.appearances.clone();
        let mut place = (place.0 + creature.offset.0, place.1 + creature.offset.1);
        if self.floor == Some(at.z) && creature.id != 0 {
            let lowest = bodies(&files, creature, at).into_iter().flatten().next();
            let (across, up) = lowest.map_or((0, 0), |body| body.still.thing.shift);
            let raised = elevation as f32;
            let corner = (place.0 - raised - f32::from(across), place.1 - raised - f32::from(up));
            self.add_spot(creature.id, at, corner);
            self.frames(creature, corner);
        }
        self.light(creature.lit);
        for body in bodies(&files, creature, at).into_iter().flatten() {
            self.body(body, creature.feet, place, elevation, now);
            // Who rides is moved with the mount.
            let (across, up) = body.still.thing.shift;
            place = (place.0 - f32::from(across), place.1 - f32::from(up));
        }
        self.light(None);
    }

    fn body(&mut self, body: Body<'_>, feet: Option<(u64, u64)>, place: (f32, f32), elevation: i32, now: u64) {
        let Some((time, takes)) = feet else {
            return self.animated(body.still, place, elevation, now);
        };
        self.next_change = 0;
        let Some(walking) = body.walking else {
            return self.animated(body.still, place, elevation, now);
        };
        let phases = u32::from(walking.thing.phases);
        match self.ready_phase(walking, foot(time, takes, phases)) {
            Some(phase) => self.figure(walking, phase, place, elevation),
            None => self.animated(body.still, place, elevation, now),
        }
    }

    fn is_one_tile(&self, object: &Appearance) -> bool {
        let sprite = self.appearances.sprite(object, Look::default());
        sprite.and_then(|id| self.loader.size_of(id)) == Some((TILE as u32, TILE as u32))
    }

    fn animated(&mut self, figure: Figure<'_>, place: (f32, f32), elevation: i32, now: u64) {
        let mut shown = 0;
        if let Some((phase, left)) = self.appearances.phase(figure.thing, now) {
            self.next_change = self.next_change.min(left);
            shown = self.ready_phase(figure, phase).unwrap_or(phase);
        }
        self.figure(figure, shown, place, elevation);
    }

    /// Until a phase is ready the one before it stays, so that nothing blinks.
    fn ready_phase(&mut self, figure: Figure<'_>, phase: u32) -> Option<u32> {
        let files = self.appearances.clone();
        let phases = u32::from(figure.thing.phases);
        let mut before = (0..phases).map(|back| (phase + phases - back) % phases);
        let mut is_ready =
            |phase: &u32| figure.sprites(&files, *phase).all(|id| self.world.sprites.place(id).is_some());
        let ready = before.find(|phase| is_ready(phase));
        if ready != Some(phase) {
            self.wanted.extend(figure.sprites(&files, phase));
        }
        ready
    }

    fn figure(&mut self, figure: Figure<'_>, phase: u32, (x, y): (f32, f32), elevation: i32) {
        let files = self.appearances.clone();
        for look in figure.looks(phase) {
            let mask = figure.mask(look).and_then(|look| files.sprite(figure.thing, look));
            // Without its colors yet, it is still better than nothing.
            let painted = mask.and_then(|id| {
                let mask = self.world.sprites.place(id);
                if mask.is_none() {
                    self.wanted.push(id);
                }
                Some(Paint { mask: mask?, colors: figure.colors? })
            });
            self.sprite(figure.thing, look, painted, x - elevation as f32, y - elevation as f32);
        }
    }

    /// The bottom right corner of a sprite is the one of its tile.
    fn sprite(&mut self, thing: &Appearance, look: Look, paint: Option<Paint>, x: f32, y: f32) {
        let Some(id) = self.appearances.sprite(thing, look) else {
            return;
        };
        let Some(place) = self.world.sprites.place(id) else {
            self.wanted.push(id);
            self.missing += u32::from(self.would_be_seen(thing, id, x, y));
            return;
        };
        let x = x + (TILE - i32::from(place.width) - i32::from(thing.shift.0)) as f32;
        let y = y + (TILE - i32::from(place.height) - i32::from(thing.shift.1)) as f32;
        self.world.paint(place, paint, x, y);
    }

    fn would_be_seen(&self, thing: &Appearance, sprite: u32, x: f32, y: f32) -> bool {
        let Some((width, height)) = self.loader.size_of(sprite) else {
            return false;
        };
        let (right, bottom) = (x as i32 + TILE - i32::from(thing.shift.0), y as i32 + TILE - i32::from(thing.shift.1));
        let across = right > 0 && right - (width as i32) < COLUMNS * TILE;
        across && bottom > 0 && bottom - (height as i32) < LINES * TILE
    }

    /// The highest floor there can be to see.
    fn highest_floor(camera: Position) -> u8 {
        if camera.z > GROUND_FLOOR { View { center: camera }.floors().0.max(GROUND_FLOOR + 1) } else { 0 }
    }

    /// The highest floor that is seen: a roof over the camera hides itself and everything above it.
    fn first_floor(&mut self, land: &dyn Land, camera: Position) -> u8 {
        let highest = Self::highest_floor(camera);
        let mut first = highest;
        for (x, y) in [(0, 0), (0, -1), (-1, 0), (1, 0), (0, 1)] {
            let middle = (x, y) == (0, 0);
            let Some(near) = camera.moved(x, y, 0) else { continue };
            if !middle && self.blocks_sight(land, near) {
                continue;
            }
            for up in 1..=i32::from(camera.z - highest) {
                // Right above, and above in the picture.
                let hidden = [near.moved(0, 0, -up), near.moved(up, up, -up)]
                    .into_iter()
                    .flatten()
                    .any(|above| self.is_roof(land, above, middle));
                if hidden {
                    first = first.max(camera.z - up as u8 + 1);
                    break;
                }
            }
        }
        first
    }

    fn blocks_sight(&mut self, land: &dyn Land, at: Position) -> bool {
        self.contents.clear();
        land.read(at, &mut self.contents);
        let mut objects = self.contents.items.iter().filter_map(|item| self.appearances.object(item.id));
        objects.any(|object| object.flags.has(Flags::BLOCKS_SIGHT))
    }

    // ASSUMED(15.40): the same rule as the OTClient, still to be compared with the official client.
    fn is_roof(&mut self, land: &dyn Land, at: Position, middle: bool) -> bool {
        self.contents.clear();
        land.read(at, &mut self.contents);
        let first = self.contents.items.first().and_then(|item| self.appearances.object(item.id));
        first.is_some_and(|object| {
            let flags = object.flags;
            let covers = flags.has(Flags::BOTTOM) && (middle || flags.has(Flags::BLOCKS_SIGHT));
            !flags.has(Flags::DONT_HIDE) && (flags.has(Flags::GROUND) || covers)
        })
    }
}

/// Finds what is on the screen.
pub trait Sight {
    /// The tile that is seen at a point of the screen, with the picture at `place`: the highest one that has something,
    /// or the one of the floor of the camera.
    fn tile_at(&self, at: Point, place: Rect, is_seen: &dyn Fn(Position) -> bool) -> Option<Position>;
}

impl Sight for MapView {
    // ASSUMED(15.40): by the ground of the tiles, as the OTClient, even where something tall leans over them.
    fn tile_at(&self, at: Point, place: Rect, is_seen: &dyn Fn(Position) -> bool) -> Option<Position> {
        let floor = self.floor.filter(|_| place.contains(at))?;
        let zoom = place.width / (COLUMNS * TILE) as f32;
        let shift = self.world.shift;
        let (x, y) = ((at.x - place.x) / zoom + shift.x, (at.y - place.y) / zoom + shift.y);
        let tile = |z: u8| {
            let above = (i32::from(floor) - i32::from(z)) * TILE;
            let x = (x.floor() as i32 + self.corner.0 + above).div_euclid(TILE);
            let y = (y.floor() as i32 + self.corner.1 + above).div_euclid(TILE);
            Some(Position { x: u16::try_from(x).ok()?, y: u16::try_from(y).ok()?, z })
        };
        (self.highest..floor).filter_map(tile).find(|&tile| is_seen(tile)).or_else(|| tile(floor))
    }
}

/// The size of the picture of the map, before it is enlarged.
pub const SEEN: Size = Size { width: (COLUMNS * TILE) as f32, height: (LINES * TILE) as f32 };
/// Around the map, with its frame of one pixel, as in the official client.
const MARGIN: f32 = 5.0;

/// The room around the map, in whole pixels of the screen.
pub fn margin(scale: f32) -> f32 {
    (MARGIN * scale).round()
}

/// Where the map goes when it has a frame.
pub fn framed(room: Rect, scale: f32, is_whole: bool) -> Rect {
    let margin = margin(scale);
    let inside = Rect::new(room.x + margin, room.y + margin, room.width - 2.0 * margin, room.height - 2.0 * margin);
    place(inside, is_whole)
}

/// Where the map goes in the room it has: in the middle, as large as it fits. When only whole sizes are wanted, it is
/// one, two or more times its own, or half of it.
pub fn place(room: Rect, is_whole: bool) -> Rect {
    let seen = SEEN;
    let zoom = (room.width.max(1.0) / seen.width).min(room.height.max(1.0) / seen.height);
    let zoom = match zoom {
        _ if !is_whole => zoom,
        1.0.. => zoom.floor(),
        0.5.. => 0.5,
        // There is no room for any of them.
        _ => zoom,
    };
    let (wide, tall) = ((seen.width * zoom).round(), (seen.height * zoom).round());
    let middle = |start: f32, room: f32, size: f32| (start + (room - size) / 2.0).round();
    Rect::new(middle(room.x, room.width, wide), middle(room.y, room.height, tall), wide, tall)
}
