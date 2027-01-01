// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The map of the Cyclopedia: the whole world as it is, what the character discovered of it and what is marked there.

mod camera;
mod known;
mod paint;
mod pictures;
mod pins;
mod shown;
mod taste;
#[cfg(test)]
mod tests;
mod zones;

use std::collections::HashSet;
use std::time::{Duration, Instant};

use kinetix_assets::Ground;
use kinetix_core::{GROUND_FLOOR, Position};
use kinetix_explored::{Explored, Marks};
use kinetix_protocol::{AtlasNews, AtlasRequest, Order};
use kinetix_render::Point;
use kinetix_ui::Value;

use crate::game::Game;
use crate::layouts::Layouts;
use crate::minimap::Wake;
use crate::stage::Stage;
use camera::{Camera, HEIGHT, WIDTH};
use known::Known;
use paint::{Canvas, Looks, Manner, pixels_of};
use pictures::Pictures;
use pins::Pin;
use taste::{Picked, Taste};
use zones::Zones;

/// The name of what is drawn, for the windows.
pub const PICTURE: &str = "atlas";
const WINDOW: &str = "cyclopedia";
const QUESTION: &str = "map-question";
const TAB: &str = "cyclopedia-choice.tab";
const DATA: &str = "cyclopedia.atlas";
/// What the player does in the page.
pub const CHOICE: &str = "cyclopedia-choice.atlas";
/// What is kept of each character.
const KEPT: &str = "atlas";
/// How far the pointer goes with the button down before the map goes with it, in interface pixels.
const DRAGGED: f32 = 3.0;
/// Tiles to each side of the character where a click also walks.
const REACH: u16 = 110;
/// What is chosen gets lighter and darker again. ASSUMED(15.40): the unit of its time was not read.
const PULSE: Duration = Duration::from_millis(40);
const FRAME: Duration = Duration::from_millis(16);
/// Things are often changed many at once.
const KEEP_AFTER: Duration = Duration::from_secs(1);
/// What has the character with it and in the bank.
const GOLD: [u8; 2] = [0, 1];
const FOLDS: [&str; 3] = ["display", "navigation", "picked"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Deed {
    Donate { area: u16, gold: u32 },
    Reset(u16),
}

struct Press {
    last: Point,
    from: Point,
    is_drag: bool,
}

/// What a picture of the world was made of.
#[derive(Debug, Clone, Copy, PartialEq)]
struct MadeOf {
    camera: Camera,
    manner: Manner,
    /// Of what was seen below the surface.
    revision: u64,
}

/// Only while it is seen.
struct Page {
    pictures: Pictures,
    zones: Zones,
    camera: Camera,
    canvas: Canvas,
    looks: Looks,
    pins: Vec<Pin>,
    /// The pixels of what is chosen.
    chosen: Vec<u32>,
    painted: Option<MadeOf>,
    press: Option<Press>,
    /// Where the pointer is in the picture.
    pointer: Option<Point>,
    began: Instant,
    light: f32,
    own: Option<Position>,
    question: Option<Deed>,
    changes: u32,
    /// What the window was told with.
    seen: Taste,
    /// When what is chosen gets lighter or darker.
    light_at: Option<Instant>,
    /// What was kept, and when to keep what changed.
    kept: Taste,
    keep_at: Option<Instant>,
}

#[derive(Default)]
pub struct Atlas {
    known: Known,
    taste: Taste,
    page: Option<Page>,
    /// The subareas whose points were asked for.
    asked: HashSet<u16>,
    orders: Vec<Order>,
}

/// What the map is made from, besides its own files.
pub struct Around<'a> {
    pub game: &'a Game,
    pub explored: &'a mut Explored,
    pub marks: &'a Marks,
    pub own: Option<Position>,
    pub layouts: &'a Layouts,
}

fn put(stage: &mut Stage, name: &str, value: Value) {
    let path = format!("{DATA}.{name}");
    if stage.value(&path) != value {
        stage.change(&path, value);
    }
}

fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    let path = format!("{CHOICE}.{name}");
    let value = Some(stage.value(&path)).filter(|value| *value != Value::Nil)?;
    stage.change(&path, Value::Nil);
    Some(value)
}

fn small(value: &Value) -> Option<u16> {
    value.number().map(|number| number as u16)
}

impl Atlas {
    pub fn hear(&mut self, news: &AtlasNews) {
        self.known.hear(news);
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(QUESTION);
        stage.change(QUESTION, Value::Nil);
        *self = Self::default();
    }

    /// What to ask the server for.
    pub fn take_orders(&mut self) -> Vec<Order> {
        std::mem::take(&mut self.orders)
    }

    pub fn wake_at(&self) -> Option<Instant> {
        let page = self.page.as_ref()?;
        [page.light_at, page.keep_at].into_iter().flatten().min()
    }

    /// Returns whether there is something new to draw.
    pub fn update(&mut self, now: Instant, around: Around<'_>, wake: &Wake, stage: &mut Stage) -> bool {
        let is_seen = stage.interface.is_open(WINDOW) && stage.text(TAB) == "map";
        if !is_seen {
            if let Some(page) = self.page.take() {
                if page.kept != self.taste {
                    around.layouts.keep_own(KEPT, Some(self.taste.kept()));
                }
                stage.close(QUESTION);
                stage.change(DATA, Value::Nil);
                stage.change(CHOICE, Value::Nil);
            }
            return false;
        }
        if self.page.is_none() {
            self.begin(now, &around, wake, stage);
        }
        let Some(mut page) = self.page.take() else { return false };
        self.follow(now, &mut page, &around, stage);
        let is_new = self.draw(now, &mut page, around, stage);
        self.page = Some(page);
        is_new
    }

    fn begin(&mut self, now: Instant, around: &Around<'_>, wake: &Wake, stage: &mut Stage) {
        let pictures = Pictures::start(around.game.world.clone(), wake.clone());
        let Ok(pictures) = pictures.inspect_err(|error| eprintln!("the map of the world is not seen: {error}")) else {
            return;
        };
        self.taste = Taste::read(around.layouts.read_own(KEPT).as_ref());
        let mut camera = Camera::default();
        if let Some(own) = around.own {
            camera.center_on(own);
        }
        let ground = if self.taste.ground == Ground::Seen { "seen" } else { "drawn" };
        let folds = FOLDS.into_iter().zip(self.taste.open).map(|(name, open)| (name, open.into()));
        let choice = Value::map([
            ("ground", ground.into()),
            ("all", self.taste.shows_all().into()),
            ("separator", self.taste.separator.into()),
            ("open", Value::Map(folds.map(|(name, open)| (name.to_owned(), open)).collect())),
        ]);
        stage.change(CHOICE, choice);
        self.page = Some(Page {
            pictures,
            zones: Zones::default(),
            camera,
            canvas: Canvas::default(),
            looks: Looks::open(stage.root()),
            pins: Vec::new(),
            chosen: Vec::new(),
            painted: None,
            press: None,
            pointer: None,
            began: now,
            light: 0.0,
            own: None,
            question: None,
            changes: u32::MAX,
            light_at: None,
            seen: self.taste.clone(),
            kept: self.taste.clone(),
            keep_at: None,
        });
    }

    /// Does what the player asked for in the window.
    fn follow(&mut self, now: Instant, page: &mut Page, around: &Around<'_>, stage: &mut Stage) {
        if let Some(floor) = take(stage, "floor").and_then(|floor| small(&floor)) {
            page.camera.show(floor.min(u8::MAX.into()) as u8);
        }
        if let Some(floors) = take(stage, "floors").and_then(|floors| floors.number()) {
            page.camera.show(page.camera.floor.saturating_add_signed(floors as i8));
        }
        if let Some(way) = take(stage, "way") {
            let part = |name: &str| way.get(name).and_then(Value::number).unwrap_or(0.0) as i32;
            match (part("x"), part("y"), around.own) {
                (0, 0, Some(own)) => page.camera.center_on(own),
                (x, y, _) => page.camera.scroll(x.signum(), y.signum()),
            }
        }
        for (name, around) in [("zoom", None), ("wheel", page.pointer)] {
            if let Some(steps) = take(stage, name).and_then(|steps| steps.number()) {
                page.camera.zoom(steps as i32, around, now);
            }
        }
        match take(stage, "flip") {
            Some(Value::Text(name)) => match name.as_str() {
                "people" => self.taste.people ^= true,
                "passages" => self.taste.passages ^= true,
                "houses" => self.taste.houses ^= true,
                _ => {}
            },
            Some(icon) => small(&icon).into_iter().for_each(|icon| self.taste.flip(icon.min(255) as u8)),
            None => {}
        }
        let (all, was_all) = (format!("{CHOICE}.all"), page.seen.shows_all());
        if stage.is_true(&all) != was_all {
            self.taste.show_all(!was_all);
        } else if self.taste.shows_all() != was_all {
            stage.change(&all, (!was_all).into());
        }
        if let Some(region) = take(stage, "region").and_then(|region| small(&region)) {
            let is_area = around.game.world.region(region).is_some_and(|region| region.is_area);
            self.taste.picked = Some(if is_area { Picked::Area(region) } else { Picked::Subarea(region) });
        }
        let is_drawn = stage.text(&format!("{CHOICE}.ground")) == "drawn";
        self.taste.ground = if is_drawn { Ground::Drawn } else { Ground::Seen };
        self.taste.separator = stage.number(&format!("{CHOICE}.separator")).unwrap_or(0.0).clamp(0.0, 100.0);
        self.taste.open = FOLDS.map(|name| stage.is_true(&format!("{CHOICE}.open.{name}")));
        self.ask(page, around, stage);
        if self.taste == page.kept {
            page.keep_at = None;
        } else if page.keep_at.is_none_or(|at| at <= now) {
            if page.keep_at.take().is_some() {
                around.layouts.keep_own(KEPT, Some(self.taste.kept()));
                page.kept = self.taste.clone();
            } else {
                page.keep_at = Some(now + KEEP_AFTER);
            }
        }
        if let Some(Picked::Subarea(subarea)) = self.taste.picked {
            let area = shown::area_of(&around.game.world, subarea).map(|area| area.number);
            if self.known.progress(subarea, area) == known::Progress::Waited && self.asked.insert(subarea) {
                self.orders.push(Order::Atlas(AtlasRequest::ShowPoints(subarea)));
            }
        }
    }

    /// Nothing is given or taken away before the player agrees.
    fn ask(&mut self, page: &mut Page, around: &Around<'_>, stage: &mut Stage) {
        let world = &around.game.world;
        let name = |region: u16| world.region(region).map(|region| region.name.to_string()).unwrap_or_default();
        let purse = GOLD.into_iter().map(|kind| around.game.state.resource(kind)).fold(0, u64::saturating_add);
        let amount = stage.number(&format!("{CHOICE}.amount")).unwrap_or(0.0).max(0.0) as u64;
        put(stage, "can-give", (amount > 0 && amount <= purse).into());
        let picked = match self.taste.picked {
            Some(Picked::Area(area)) => (Some(area), None),
            Some(Picked::Subarea(subarea)) => (shown::area_of(world, subarea).map(|area| area.number), Some(subarea)),
            _ => (None, None),
        };
        let gives = take(stage, "gives").is_some() && amount > 0 && amount <= purse;
        let asked = match (gives, picked) {
            (true, (Some(area), _)) => {
                stage.change(&format!("{CHOICE}.amount"), Value::Nil);
                let given = Value::map([
                    ("about", "donate".into()),
                    ("name", name(area).into()),
                    ("gold", Value::Number(amount as f64)),
                ]);
                let gold = amount.min(u32::MAX.into()) as u32;
                Some((Deed::Donate { area, gold }, given))
            }
            (_, (_, Some(subarea))) if take(stage, "resets").is_some() => {
                let given = Value::map([("about", "reset".into()), ("name", name(subarea).into())]);
                Some((Deed::Reset(subarea), given))
            }
            _ => None,
        };
        if let Some((deed, given)) = asked {
            page.question = Some(deed);
            stage.change(QUESTION, given);
            stage.open_window(QUESTION);
            return;
        }
        let is_agreed = take(stage, "agreed").is_some();
        if page.question.is_none() || stage.interface.is_open(QUESTION) && !is_agreed {
            return;
        }
        let deed = page.question.take().filter(|_| is_agreed);
        stage.close(QUESTION);
        self.orders.extend(deed.map(|deed| {
            Order::Atlas(match deed {
                Deed::Donate { area, gold } => AtlasRequest::Donate { area, gold },
                Deed::Reset(subarea) => AtlasRequest::ResetPoints(subarea),
            })
        }));
        if let Some(Deed::Reset(subarea)) = deed {
            self.asked.remove(&subarea);
        }
    }

    fn draw(&mut self, now: Instant, page: &mut Page, around: Around<'_>, stage: &mut Stage) -> bool {
        let world = &around.game.world;
        let turns = page.camera.update(now);
        let (opened, zones) = page.pictures.update();
        let has_zones = !zones.is_empty();
        page.zones.add(zones);
        let floor = page.camera.floor;
        let is_below = floor > GROUND_FLOOR;
        if is_below {
            let (first, last) = page.camera.corners(floor);
            around.explored.want(first, last, floor);
        }
        let manner = Manner { ground: self.taste.ground, separator: self.taste.separator / 100.0 };
        let revision = if is_below { around.explored.revision() } else { 0 };
        let made_of = MadeOf { camera: page.camera, manner, revision };
        let is_new = page.painted != Some(made_of);
        page.painted = Some(made_of);
        let is_painted = is_new || opened && !is_below;
        if is_painted {
            if is_below {
                page.canvas.paint_explored(&page.camera, around.explored);
            } else {
                page.canvas.paint(&page.camera, manner, world, &mut page.pictures);
            }
        }
        let has_choice = page.seen != self.taste;
        let has_news = page.changes != self.known.changes || page.own != around.own || has_zones || has_choice;
        // The side of the map goes to what was picked after it is there.
        put(stage, "reveals", (!has_choice || page.seen.picked == self.taste.picked).into());
        if is_new || has_news {
            (page.changes, page.own, page.seen) = (self.known.changes, around.own, self.taste.clone());
            page.chosen = match self.taste.picked {
                _ if is_below => Vec::new(),
                Some(Picked::Subarea(subarea)) => pixels_of(&[subarea], &page.camera, &page.zones),
                Some(Picked::Area(area)) => {
                    let subareas = world.region(area).map(|area| &*area.subareas).unwrap_or_default();
                    pixels_of(subareas, &page.camera, &page.zones)
                }
                _ => Vec::new(),
            };
            self.show(page, &around, stage);
        }
        let pins = pins::all(&page.camera, &self.taste, world, &self.known, around.marks, around.own);
        let has_pins = page.pins != pins;
        page.pins = pins;
        self.point(page, around.game, stage);
        let is_due = page.light_at.is_some_and(|at| at <= now);
        if !is_painted && !has_news && !has_pins && !is_due && !turns {
            return false;
        }
        let passed = now.saturating_duration_since(page.began).as_millis() as f32 / 100.0;
        page.light = 0.75 * (0.65 + 0.15 * passed.sin());
        let pulses = !page.chosen.is_empty();
        let due = if turns || has_choice { Some(FRAME) } else { pulses.then_some(PULSE) };
        page.light_at = due.map(|after| now + after);
        let pixels = page.canvas.finish(&page.chosen, page.light, &page.pins, &page.looks);
        stage.images.draw(PICTURE, WIDTH, HEIGHT, pixels);
        true
    }

    /// Tells the window everything besides the picture.
    fn show(&self, page: &Page, around: &Around<'_>, stage: &mut Stage) {
        let (world, floor) = (&around.game.world, page.camera.floor);
        put(stage, "floor", u32::from(floor).into());
        put(stage, "is-below", (floor > GROUND_FLOOR).into());
        put(stage, "filters", shown::filters(&self.taste));
        let names = match self.taste.picked {
            _ if floor > GROUND_FLOOR => Value::List(Vec::new()),
            picked => shown::names(&page.camera, world, &self.known, picked),
        };
        put(stage, "names", names);
        let here = around.own.filter(|own| own.z <= GROUND_FLOOR);
        let here = here.and_then(|own| page.zones.at((own.x.into(), own.y.into())));
        let here = here.and_then(|subarea| shown::area_of(world, subarea));
        put(stage, "here", here.map_or(Value::Nil, |area| area.name.to_string().into()));
        put(stage, "speed", u32::from(self.known.speed).into());
        let words = shown::words(stage);
        let picked = self.taste.picked;
        let picked = picked.map(|picked| shown::picked(picked, world, &self.known, &around.game.races, &words));
        drop(words);
        put(stage, "picked", picked.unwrap_or(Value::Nil));
    }

    /// What the pointer rests on says what it is.
    fn point(&self, page: &Page, game: &Game, stage: &mut Stage) {
        let pin = page.pointer.filter(|_| page.press.as_ref().is_none_or(|press| !press.is_drag));
        let pin = pin.and_then(|at| pins::under(at, &page.pins, &page.looks));
        let pointed = pin.and_then(|pin| {
            let ((x, y), (width, height)) = page.looks.place(pin)?;
            let text = shown::said(&pin.says, &game.world, &shown::words(stage));
            let number = |number: i32| Value::Number(number.into());
            Some(Value::map([
                ("x", number(x)),
                ("y", number(y)),
                ("width", number(width)),
                ("height", number(height)),
                ("text", text.into()),
            ]))
        });
        put(stage, "pointed", pointed.unwrap_or(Value::Nil));
    }

    /// The pointer moved. Where it is in the picture, if it is over it.
    pub fn moved(&mut self, at: Point, scale: f32, inside: Option<Point>) {
        let Some(page) = &mut self.page else { return };
        page.pointer = inside;
        let Some(press) = &mut page.press else { return };
        let far = DRAGGED * scale;
        press.is_drag |= (at.x - press.from.x).abs() > far || (at.y - press.from.y).abs() > far;
        if press.is_drag {
            let moved = |last: f32, at: f32| f64::from((last - at) / scale);
            page.camera.drag(moved(press.last.x, at.x), moved(press.last.y, at.y));
            press.last = at;
        }
    }

    pub fn press(&mut self, at: Point) {
        if let Some(page) = &mut self.page {
            page.press = Some(Press { last: at, from: at, is_drag: false });
        }
    }

    /// Returns where the character goes, when the click was for that too.
    pub fn release(&mut self, inside: Option<Point>, stage: &Stage) -> Option<Position> {
        let page = self.page.as_mut()?;
        let press = page.press.take()?;
        // A name was pressed.
        let is_name = stage.value(&format!("{CHOICE}.region")) != Value::Nil;
        let at = inside.filter(|_| !press.is_drag && !is_name)?;
        let passages = page.pins.iter().filter(|pin| matches!(pin.says, pins::Says::Passage(_)));
        let passage = pins::under(at, &passages.cloned().collect::<Vec<_>>(), &page.looks).map(|pin| pin.tile);
        if let Some(passage) = passage {
            self.taste.picked = Some(Picked::Passage(passage));
            return None;
        }
        if page.camera.floor <= GROUND_FLOOR {
            let tile = page.camera.tile_at(at, GROUND_FLOOR)?;
            if let Some(subarea) = page.zones.at((tile.x.into(), tile.y.into())) {
                self.taste.picked = Some(Picked::Subarea(subarea));
            }
        }
        // ASSUMED(15.40): the button that picks a place also walks to it, when it is near.
        let own = page.own?;
        let is_above = own.z <= GROUND_FLOOR && page.camera.floor <= GROUND_FLOOR;
        let to = page.camera.tile_at(at, if is_above { own.z } else { page.camera.floor })?;
        let is_near = to.z == own.z && own.x.abs_diff(to.x) <= REACH && own.y.abs_diff(to.y) <= REACH;
        is_near.then_some(to)
    }

    /// The tile under a point of the picture, or the one of the mark that is there.
    pub fn tile_at(&self, at: Point) -> Option<Position> {
        let page = self.page.as_ref()?;
        let marks: Vec<_> = page.pins.iter().filter(|pin| pin.look == pins::Look::Mark).cloned().collect();
        let mark = pins::under(at, &marks, &page.looks).map(|pin| pin.tile);
        mark.or_else(|| page.camera.tile_at(at, page.camera.floor))
    }

    /// Whether the pointer is over the map, which then hears some keys.
    pub fn is_pointed(&self) -> bool {
        self.page.as_ref().is_some_and(|page| page.pointer.is_some())
    }
}
