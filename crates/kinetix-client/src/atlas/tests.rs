// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The map in its real window, over a small world without pictures.

use std::rc::Rc;
use std::sync::Arc;

use kinetix_assets::{Houses, WorldMap};
use kinetix_protocol::{AreaShare, Donated, Message};

use super::camera::START;
use super::*;
use crate::arguments::Arguments;
use crate::hands::Button;
use crate::map::dressed_files;
use crate::minimap::Minimap;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const NORTH: u16 = 9;
const HILL: u16 = 3;
const PRICE: u64 = 1000;

fn group(name: u8, inside: &[u8]) -> Vec<u8> {
    [&[name << 3 | 2, inside.len() as u8], inside].concat()
}

/// A number of up to fourteen bits.
fn long(number: u16) -> [u8; 3] {
    [number as u8 | 0x80, (number >> 7) as u8 | 0x80, (number >> 14) as u8]
}

/// An area with a name in the middle of what is seen first, and its only subarea a little above.
fn world() -> WorldMap {
    let place = |y: u16| group(5, &[&[8][..], &long(START.x), &[16], &long(y), &[24, 7]].concat());
    let area = [&[8, NORTH as u8][..], &group(2, b"North"), &[24, 1, 32, HILL as u8], &place(START.y)].concat();
    let subarea = [&[8, HILL as u8][..], &group(2, b"Hill"), &[24, 2], &place(START.y - 20)].concat();
    WorldMap::read(&[group(1, &area), group(1, &subarea)].concat()).unwrap()
}

struct Explorer {
    stage: Stage,
    game: Game,
    map: Minimap,
    now: Instant,
}

impl Explorer {
    fn new(language: &str) -> Self {
        let given = ["--root", PROJECT, "--language", language, "--open", "cyclopedia"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let mut game = Game::new(Rc::new(dressed_files(&[])));
        game.world = Arc::new(world());
        let mut new = Self { stage, game, map: Minimap::new(None, Arc::new(|| {})), now: Instant::now() };
        new.game.state.apply(&Message::Map { center: START, tiles: Vec::new() }, &|_| false).unwrap();
        new.map.open(&mut new.stage);
        new.hear(AtlasNews::Discovered {
            areas: vec![AreaShare { area: NORTH, grade: 1, percent: 40 }],
            done: Vec::new(),
            left: vec![HILL],
        });
        let areas = vec![Donated { area: NORTH, is_improved: false, gold: 250 }];
        new.hear(AtlasNews::Donations { price: PRICE, areas });
        new.game.state.apply(&Message::Resource { kind: 0, amount: 600 }, &|_| false).unwrap();
        new.stage.change(TAB, "map".into());
        new.step();
        new
    }

    fn hear(&mut self, news: AtlasNews) {
        self.map.hear(&Message::Atlas(news), self.now);
    }

    /// Long enough for the map to stop. Returns what the server is asked for.
    fn step(&mut self) -> Vec<Order> {
        for _ in 0..3 {
            self.now += Duration::from_millis(300);
            self.stage.update();
            self.map.update(self.now, &self.game, &mut self.stage, &Layouts::default());
        }
        self.stage.update();
        assert_eq!(self.stage.problem(), None);
        self.map.take_orders()
    }

    fn click(&mut self, part: &str) -> Vec<Order> {
        self.stage.click(part).unwrap_or_else(|| panic!("{part}"));
        self.step()
    }

    fn told(&self, name: &str) -> String {
        self.stage.text(&format!("{DATA}.{name}"))
    }

    fn name_at(&self) -> (f64, f64) {
        let part = |part: &str| self.stage.number(&format!("{DATA}.names.0.{part}")).unwrap();
        (part("x"), part("y"))
    }

    fn point(&mut self, x: f32, y: f32) -> Point {
        let area = self.stage.interface.area(".atlas").unwrap();
        let at = Point { x: area.x + x, y: area.y + y };
        self.stage.interface.pointer_moved(at.x, at.y);
        self.map.moved(at, &self.stage);
        at
    }
}

#[test]
fn names_change_with_the_distance() {
    let mut player = Explorer::new("en");
    assert_eq!((player.told("names.0.name"), player.told("names.0.state")), ("Hill".into(), "open".into()));
    // The buttons are below what is seen first.
    player.stage.change(&format!("{CHOICE}.open.display"), false.into());
    player.step();
    player.click("#cyclopedia .zoom-out");
    assert_eq!((player.told("names.0.name"), player.told("names.0.state")), ("North".into(), "current".into()));
    assert!(player.stage.interface.area("map-name .raids").is_none(), "no raid comes");
    player.hear(AtlasNews::AreaRaids(NORTH, 2));
    player.step();
    assert!(player.stage.interface.area("map-name .raids").is_some());
}

#[test]
fn many_turns_of_the_wheel_at_once_all_count() {
    let mut player = Explorer::new("en");
    player.point(100.0, 100.0);
    for _ in 0..2 {
        player.stage.interface.wheel(-1.0);
    }
    player.step();
    assert_eq!(player.told("names.0.name"), "North");
    let far = player.name_at();
    player.stage.interface.wheel(1.0);
    player.step();
    let near = player.name_at();
    assert!((near.0 - 100.0 - 2.0 * (far.0 - 100.0)).abs() <= 2.0, "what is under the pointer stays: {far:?} {near:?}");
}

#[test]
fn the_map_goes_with_the_pointer_also_from_a_name() {
    let mut player = Explorer::new("en");
    for (x, y) in [(100.0, 100.0), (245.0, 166.0)] {
        let (before, at) = (player.name_at(), player.point(x, y));
        player.map.press(Button::Left, at, &player.stage);
        player.stage.interface.pointer_pressed();
        player.point(x + 30.0, y - 20.0);
        player.point(x + 60.0, y - 40.0);
        player.stage.interface.pointer_released();
        player.map.release(Button::Left, &mut player.stage);
        player.step();
        let after = player.name_at();
        assert_eq!((after.0 - before.0, after.1 - before.1), (60.0, -40.0), "from {x}, {y}");
        assert_eq!(player.told("picked.name"), "", "nothing is picked");
        player = Explorer::new("en");
    }
}

#[test]
fn gold_is_given_only_after_the_player_agrees() {
    let mut player = Explorer::new("en");
    let asked = player.click("map-name .name");
    assert_eq!(asked, [Order::Atlas(AtlasRequest::ShowPoints(HILL))]);
    let picked = ["kind", "area", "name", "state", "percent"].map(|name| player.told(&format!("picked.{name}")));
    assert_eq!(picked, ["subarea", "North", "Hill", "waited", "40"]);
    player.stage.change(&format!("{CHOICE}.amount"), 601.into());
    player.step();
    assert!(!player.stage.is_true(&format!("{DATA}.can-give")), "more than there is");
    for (answer, orders) in [("#no", 0), ("#yes", 1)] {
        player.stage.change(&format!("{CHOICE}.amount"), 600.into());
        player.step();
        player.stage.change(&format!("{CHOICE}.gives"), true.into());
        assert!(player.step().is_empty());
        assert!(player.stage.interface.is_open(QUESTION));
        let asked = player.click(&format!("#map-question {answer}"));
        assert_eq!(asked.len(), orders);
        assert!(!player.stage.interface.is_open(QUESTION));
        assert!(asked.iter().all(|it| *it == Order::Atlas(AtlasRequest::Donate { area: NORTH, gold: 600 })));
    }
}

#[test]
fn points_are_told_and_can_be_reset() {
    let mut player = Explorer::new("en");
    player.click("map-name .name");
    player.hear(AtlasNews::Points { subarea: HILL, is_current: true, total: 7, found: vec![START] });
    player.step();
    let picked = ["state", "found", "total"].map(|name| player.told(&format!("picked.{name}")));
    assert_eq!(picked, ["found", "1", "7"]);
    player.stage.change(&format!("{CHOICE}.resets"), true.into());
    player.step();
    assert_eq!(player.click("#map-question #yes"), [Order::Atlas(AtlasRequest::ResetPoints(HILL))]);
}

#[test]
fn nothing_stays_after_the_page_is_closed() {
    let mut player = Explorer::new("pt");
    player.click("map-name .name");
    player.stage.change(TAB, "items".into());
    player.step();
    assert_eq!((player.stage.value(DATA), player.stage.value(CHOICE)), (Value::Nil, Value::Nil));
}

#[test]
fn the_bar_of_floors_goes_below_the_surface() {
    let mut player = Explorer::new("en");
    player.stage.change(&format!("{CHOICE}.open.display"), false.into());
    player.step();
    let area = player.stage.interface.area("#cyclopedia .floors").unwrap();
    player.stage.interface.pointer_moved(area.x + 5.0, area.y + 60.0);
    player.stage.interface.pointer_pressed();
    player.step();
    player.stage.interface.pointer_released();
    player.step();
    assert_eq!(
        (player.told("floor"), player.told("is-below"), player.told("names.0.name")),
        ("8".into(), "true".into(), String::new())
    );
}

#[test]
fn the_map_goes_to_a_house_that_its_page_shows() {
    let mut player = Explorer::new("en");
    let before = player.name_at();
    let at = group(6, &[&[8][..], &long(START.x + 30), &[16], &long(START.y), &[24, 7]].concat());
    let house = group(4, &[&[8, 5][..], &group(2, b"Inn"), &at].concat());
    player.game.houses = Houses::read(&house).unwrap();
    player.stage.change(TAB, "houses".into());
    player.step();
    player.stage.change("cyclopedia-choice.shown-house", 5_u32.into());
    player.stage.change(TAB, "map".into());
    player.step();
    assert!(player.name_at().0 < before.0, "what was in the middle is at the left of the house now");
    assert_eq!(player.stage.value("cyclopedia-choice.shown-house"), Value::Nil);
}
