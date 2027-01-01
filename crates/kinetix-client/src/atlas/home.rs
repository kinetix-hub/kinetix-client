// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! A house on its piece of the world: what is built there over the map, floor by floor.

use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use kinetix_assets::{Blueprint, Blueprints, Ground};
use kinetix_core::{FLOORS, GROUND_FLOOR, Position};
use kinetix_explored::Explored;
use kinetix_render::Point;
use kinetix_ui::Value;

use super::camera::Camera;
use super::paint::{Canvas, Looks, Manner};
use super::pictures::Pictures;
use super::press::Press;
use super::{floors, put_at};
use crate::game::Game;
use crate::minimap::Wake;
use crate::pictures::home::{PICTURE, Seen};
use crate::stage::Stage;

const WINDOW: &str = "cyclopedia";
const TAB: &str = "cyclopedia-choice.tab";
/// The map under the house, and the bar with its floors.
const LAND: &str = "house-land";
const FLOORS_BAR: &str = "house-floors";
const DATA: &str = "cyclopedia.home";
pub const CHOICE: &str = "cyclopedia-choice.home";
/// The house that the page shows.
const HOUSE: &str = "cyclopedia.houses.seen";
/// Of the picture, and the pixels of a tile in it: the fewest, the most, and how many at first.
const SIZE: (u32, u32) = (186, 210);
const SCALES: (f64, f64) = (2.0, 32.0);
const FIRST_SCALE: f64 = 16.0;

/// Only while it is seen.
struct Page {
    pictures: Pictures,
    blueprints: Blueprints,
    camera: Camera,
    canvas: Canvas,
    painted: Option<(Camera, u64)>,
    press: Option<Press>,
    pointer: Option<Point>,
    /// The one that the page shows, which may be none. Not known before the first time.
    chosen: Option<Option<u32>>,
    house: Option<(Position, Rc<Blueprint>)>,
}

#[derive(Default)]
pub struct Home {
    page: Option<Page>,
}

fn open_blueprints(path: Option<&Path>) -> Blueprints {
    let all = path.map(Blueprints::open).transpose();
    let all = all.inspect_err(|error| eprintln!("what is built in the houses is not seen: {error}"));
    all.ok().flatten().unwrap_or_default()
}

impl Home {
    /// Returns whether there is something new to draw.
    pub fn update(
        &mut self,
        now: Instant,
        game: &Game,
        explored: &mut Explored,
        wake: &Wake,
        stage: &mut Stage,
    ) -> bool {
        if !stage.interface.is_open(WINDOW) || stage.text(TAB) != "houses" {
            if self.page.take().is_some() {
                stage.change(DATA, Value::Nil);
                stage.change(CHOICE, Value::Nil);
                stage.pictures.iter_mut().for_each(|pictures| pictures.home.hide());
            }
            return false;
        }
        if self.page.is_none() {
            let pictures = Pictures::start(game.world.clone(), false, wake.clone());
            let Ok(pictures) = pictures.inspect_err(|error| eprintln!("the houses are not seen: {error}")) else {
                return false;
            };
            self.page = Some(Page {
                pictures,
                blueprints: open_blueprints(game.blueprints.as_deref()),
                camera: Camera::new(SIZE, SCALES, FIRST_SCALE),
                canvas: Canvas::new(SIZE),
                painted: None,
                press: None,
                pointer: None,
                chosen: None,
                house: None,
            });
        }
        let Some(page) = &mut self.page else { return false };
        let is_other = page.choose(game, stage);
        let Some((at, plan)) = &page.house else {
            // No floor of no house.
            if is_other {
                let bar = floors::picture(GROUND_FLOOR, &(FLOORS..=FLOORS));
                stage.images.draw(FLOORS_BAR, floors::SIZE.0, floors::SIZE.1, bar);
            }
            return is_other;
        };
        let (at, plan) = (*at, plan.clone());
        page.camera.obey(CHOICE, Some(at), page.pointer, now, stage);
        // ASSUMED(15.40): no other floor than the ones of the house is seen, which are all that its bar shows.
        let of_house = plan.corner.z.min(at.z)..=plan.lowest().max(at.z).min(FLOORS - 1);
        page.camera.show(page.camera.floor.clamp(*of_house.start(), *of_house.end()));
        let turns = page.camera.update(now);
        let (opened, _) = page.pictures.update();
        let floor = page.camera.floor;
        let is_below = floor > GROUND_FLOOR;
        if is_below {
            let (first, last) = page.camera.corners(floor);
            explored.want(first, last, floor);
        }
        let made_of = (page.camera, if is_below { explored.revision() } else { 0 });
        let is_new = page.painted != Some(made_of);
        if !is_new && !(opened && !is_below) {
            return turns;
        }
        if page.painted.is_none_or(|(camera, _)| camera.floor != floor) {
            put_at(stage, &format!("{DATA}.floor"), u32::from(floor).into());
            stage.images.draw(FLOORS_BAR, floors::SIZE.0, floors::SIZE.1, floors::picture(floor, &of_house));
        }
        page.painted = Some(made_of);
        if is_below {
            page.canvas.paint_explored(&page.camera, explored);
        } else {
            let manner = Manner { ground: Ground::Seen, separator: 0.0 };
            page.canvas.paint(&page.camera, manner, &game.world, &mut page.pictures);
        }
        let pixels = page.canvas.finish(&[], 0.0, &[], &Looks::default());
        stage.images.draw(LAND, SIZE.0, SIZE.1, pixels);
        if let Some(pictures) = &mut stage.pictures {
            pictures.home.show(Seen { plan, camera: page.camera });
        }
        true
    }

    /// The pointer moved. Where it is in the picture, if it is over it.
    pub fn moved(&mut self, at: Point, scale: f32, inside: Option<Point>) {
        let Some(page) = &mut self.page else { return };
        page.pointer = inside;
        if let Some((x, y)) = page.press.as_mut().and_then(|press| press.moved(at, scale)) {
            page.camera.drag(x, y);
        }
    }

    pub fn press(&mut self, at: Point) {
        if let Some(page) = &mut self.page {
            page.press = Some(Press::new(at));
        }
    }

    pub fn release(&mut self) {
        if let Some(page) = &mut self.page {
            page.press = None;
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.page.as_ref().filter(|page| page.camera.turns()).map(|_| Instant::now() + super::FRAME)
    }
}

impl Page {
    /// Looks at the house that the page shows now. Returns whether it is another one.
    fn choose(&mut self, game: &Game, stage: &mut Stage) -> bool {
        let number = stage.number(HOUSE).map(|number| number as u32);
        if self.chosen == Some(number) {
            return false;
        }
        (self.chosen, self.painted) = (Some(number), None);
        self.house = number.and_then(|number| {
            let house = game.houses.find(number)?;
            let plan = self.blueprints.of(number).transpose();
            let plan = plan.inspect_err(|reason| eprintln!("house {number} is not seen: {reason}")).ok().flatten();
            let plan = plan.unwrap_or_else(|| Blueprint::nothing(house.at));
            Some((house.at, Rc::new(plan)))
        });
        if let Some((at, _)) = &self.house {
            self.camera.center_on(*at);
        } else {
            stage.pictures.iter_mut().for_each(|pictures| pictures.home.hide());
        }
        put_at(stage, DATA, Value::Nil);
        true
    }
}

/// Whether this is the picture of the house, which takes the pointer.
pub fn is_it(picture: &str) -> bool {
    picture == PICTURE
}
