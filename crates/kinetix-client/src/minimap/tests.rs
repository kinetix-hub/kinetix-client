// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The small map in its real window, over a small piece of the world.

use std::rc::Rc;

use kinetix_core::{Direction, Way};
use kinetix_protocol::{Creature, Greeting, Item, Kind, Outfit, Thing, Tile};
use kinetix_script::Command;

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const HOME: Position = Position { x: 1000, y: 1000, z: 7 };
const OWN: u32 = 1;
const GRASS: u16 = 1;
const WALL: u16 = 2;
const CRATE: u16 = 3;
const FIRE: u16 = 4;

/// The grass is slow and green. The wall and the crate block, and only the wall stays. Fire is avoided.
fn files() -> Appearances {
    let object = |id: u16, flags: &[u8]| {
        let inside = [&[8, id as u8][..], &[0x12, 4, 0x1A, 2, 40, 1], &[0x1A, flags.len() as u8], flags].concat();
        [vec![0x0A, inside.len() as u8], inside].concat()
    };
    let color = |color: u8| [0xF2, 1, 2, 8, color];
    let all = [
        object(GRASS, &[&[0x0A, 2, 8, 100][..], &color(24)].concat()),
        object(WALL, &[&[13 << 3, 1, 14 << 3, 1][..], &color(86)].concat()),
        object(CRATE, &[13 << 3, 1]),
        object(FIRE, &[0x80, 1, 1]),
    ];
    Appearances::read(&all.concat()).unwrap()
}

fn someone(id: u32) -> Thing {
    Thing::Creature(Box::new(Creature {
        id,
        new: Some(("Someone".into(), 0, 0)),
        kind: Kind::Player(1),
        health: 100,
        direction: Direction::South,
        outfit: Outfit::default(),
        light: (0, 0),
        speed: 200,
        icons: Vec::new(),
        echo: None,
        skull: 0,
        shield: 0,
        bubble: 0,
        frame: 0xFF,
        closeness: kinetix_protocol::Closeness::default(),
        blocks: true,
    }))
}

struct Player {
    stage: Stage,
    game: Game,
    map: Minimap,
}

impl Player {
    /// Grass everywhere in sight, with something over some of the tiles, counted from the character.
    fn new(things: &[(i32, i32, Thing)]) -> Self {
        let given = ["--root", PROJECT, "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let mut new = Self { stage, game: Game::new(Rc::new(files())), map: Minimap::new(None, Arc::new(|| {})) };
        let greeting = Greeting {
            player: OWN,
            beat: 50,
            speed: [857.36, 261.29, -4795.01],
            changes_pvp_frame: false,
            has_expert_mode: false,
            store_images: String::new(),
            coins_in_a_pack: 25,
            chooses_who_finds: false,
        };
        let item = |id| Thing::Item(Item { id, ..Item::default() });
        let mut tiles = Vec::new();
        for (y, x) in (-6..8).flat_map(|y| (-8..10).map(move |x| (y, x))) {
            let mut all = vec![item(GRASS)];
            all.extend(((x, y) == (0, 0)).then(|| someone(OWN)));
            all.extend(things.iter().filter(|thing| (thing.0, thing.1) == (x, y)).map(|thing| thing.2.clone()));
            tiles.push(Tile { at: HOME.moved(x, y, 0).unwrap(), things: all });
        }
        new.hear(&Message::Greeting(greeting));
        new.hear(&Message::Map { center: HOME, tiles });
        new.map.open(&mut new.stage);
        new.step();
        new
    }

    fn hear(&mut self, message: &Message) {
        self.game.state.apply(message, &|_| false).unwrap();
        self.map.hear(message, Instant::now());
        self.map.look(&self.game.state, &self.game.appearances);
    }

    /// Returns what the server is asked for.
    fn step(&mut self) -> (Option<Order>, Option<&'static str>) {
        self.step_at(Instant::now())
    }

    fn step_at(&mut self, now: Instant) -> (Option<Order>, Option<&'static str>) {
        for _ in 0..2 {
            self.stage.update();
            for command in std::mem::take(&mut self.stage.requests) {
                if let Command::Game(command) = command {
                    assert!(self.map.obey(command, now, &mut self.stage), "{command:?}");
                }
            }
            self.map.look(&self.game.state, &self.game.appearances);
            self.map.update(now, &self.game, &mut self.stage, &Layouts::default());
        }
        self.stage.update();
        self.map.travel(&self.game.state, &self.game.appearances)
    }

    fn click(&mut self, part: &str) -> (Option<Order>, Option<&'static str>) {
        self.stage.click(part).unwrap_or_else(|| panic!("{part}"));
        self.step()
    }

    fn point(&mut self, x: f32, y: f32) -> Point {
        let area = self.stage.interface.area(".world").unwrap();
        let at = Point { x: area.x + x, y: area.y + y };
        self.stage.interface.pointer_moved(at.x, at.y);
        self.map.moved(at, &self.stage);
        at
    }

    fn press(&mut self, x: f32, y: f32) {
        let at = self.point(x, y);
        self.map.press(Button::Left, at, &self.stage);
        self.stage.interface.pointer_pressed();
    }

    fn release(&mut self) -> (Option<Order>, Option<&'static str>) {
        self.stage.interface.pointer_released();
        self.map.release(Button::Left, &mut self.stage);
        self.step()
    }

    fn open_menu(&mut self, x: f32, y: f32) -> String {
        let at = self.point(x, y);
        self.map.press(Button::Right, at, &self.stage);
        self.stage.interface.pointer_pressed_right();
        self.stage.interface.pointer_released_right();
        self.map.release(Button::Right, &mut self.stage);
        self.step();
        self.stage.text("menu.entries.0.text")
    }
}

/// The middle of the picture, where the character is.
const MIDDLE: (f32, f32) = (53.0, 54.0);

#[test]
fn a_click_walks_around_what_is_in_the_way() {
    let item = |id| Thing::Item(Item { id, ..Item::default() });
    let mut player = Player::new(&[(1, 0, item(WALL)), (1, 1, item(CRATE)), (1, -1, someone(9)), (2, 1, item(FIRE))]);
    player.press(MIDDLE.0 + 2.0, MIDDLE.1);
    let (order, refusal) = player.release();
    let Some(Order::Path(steps)) = order else { panic!("{refusal:?}") };
    let (mut at, mut passed) = ((0, 0), Vec::new());
    for way in steps {
        at = (at.0 + way.offset().0, at.1 + way.offset().1);
        passed.push(at);
    }
    assert_eq!(at, (2, 0));
    assert!([(1, 0), (1, 1), (1, -1), (2, 1)].iter().all(|closed| !passed.contains(closed)), "{passed:?}");
    // Only once.
    assert_eq!(player.step(), (None, None));

    // Another floor.
    player.click(".zoom-out");
    player.map.move_floor(-1);
    player.step();
    player.press(MIDDLE.0, MIDDLE.1);
    assert_eq!(player.release().1, Some("First go upstairs."));
}

#[test]
fn what_is_remembered_is_what_stays() {
    let item = |id| Thing::Item(Item { id, ..Item::default() });
    let player = Player::new(&[(1, 0, item(WALL)), (1, 1, item(CRATE)), (1, -1, someone(9))]);
    let explored = &player.map.seen.as_ref().unwrap().explored;
    let known = |x, y| {
        let at = HOME.moved(x, y, 0).unwrap();
        (
            explored.color(at),
            explored.cost(at),
            seen::cost(&player.game.state, &player.game.appearances, explored, at, false),
        )
    };
    assert_eq!(known(2, 2), (24, 100, 100));
    assert_eq!(known(1, 0), (86, 255, 255));
    assert_eq!(known(1, 1), (24, 100, 255));
    assert_eq!(known(1, -1), (24, 100, 255));
    assert_eq!(known(0, 0), (24, 100, 100), "the character is not in its own way");
    assert_eq!(known(30, 0), (0, 254, 254));
}

#[test]
fn the_map_goes_with_the_pointer_and_comes_back() {
    let mut player = Player::new(&[]);
    let middle = |player: &Player| player.map.view.tile_at(Point { x: MIDDLE.0, y: MIDDLE.1 }).unwrap();
    assert_eq!(middle(&player), HOME);
    assert_eq!(player.stage.number("minimap.crosshair.x"), Some(50.0));
    player.press(MIDDLE.0, MIDDLE.1);
    player.point(MIDDLE.0 + 20.0, MIDDLE.1 - 15.0);
    assert_eq!(player.release(), (None, None), "it was not a click");
    assert_eq!(middle(&player), HOME.moved(-20, 15, 0).unwrap());
    assert_eq!(player.stage.number("minimap.crosshair.x"), Some(70.0));
    // The middle of the compass, and one of its sides: twelve pixels.
    player.click(".way.c");
    assert_eq!(middle(&player), HOME);
    player.click(".way.ne");
    assert_eq!(middle(&player), HOME.moved(12, -12, 0).unwrap());
    player.click(".zoom-in");
    player.click(".zoom-in");
    player.click(".zoom-in");
    player.click(".way.w");
    assert_eq!(middle(&player), HOME.moved(9, -12, 0).unwrap(), "four pixels for each tile");
    // The wheel over the picture, also when a mark is there.
    player.point(MIDDLE.0, MIDDLE.1);
    player.stage.interface.wheel(-2.0);
    player.step();
    assert_eq!(player.map.view.corners().1.0 - player.map.view.corners().0.0, 105);
    // Who walks is always in the middle.
    let to = Position { x: 1001, ..HOME };
    player.hear(&Message::Moved { from: kinetix_protocol::Place::Creature(OWN), to });
    player.hear(&Message::Edge { center: to, tiles: Vec::new() });
    player.step();
    assert_eq!(middle(&player), to);
}

#[test]
fn floors_change_by_the_bar() {
    let mut player = Player::new(&[]);
    let area = player.stage.interface.area(".floors").unwrap();
    let floor = |player: &Player| player.stage.number("minimap.floor");
    let mut press = |from: f32, to: f32| {
        player.stage.interface.pointer_moved(area.x + 5.0, area.y + from);
        player.stage.interface.pointer_pressed();
        player.step();
        player.stage.interface.pointer_moved(area.x + 5.0, area.y + to);
        player.step();
        player.stage.interface.pointer_released();
        player.step();
        floor(&player)
    };
    assert_eq!(press(10.0, 10.0), Some(6.0), "one up");
    assert_eq!(press(60.0, 60.0), Some(7.0), "one down");
    assert_eq!(press(32.0, 32.0), Some(7.0), "the ground itself");
    assert_eq!(press(10.0, 50.0), Some(11.0), "where the pointer is");
    assert_eq!(press(50.0, 500.0), Some(15.0));
    player.stage.interface.pointer_moved(area.x + 5.0, area.y + 5.0);
    player.stage.interface.wheel(1.0);
    player.step();
    assert_eq!(floor(&player), Some(14.0));
    assert!(player.stage.value("minimap.crosshair") == Value::Nil);
    player.click(".way.c");
    assert_eq!(floor(&player), Some(7.0), "back to the character");
    // Faster than a frame.
    player.stage.interface.pointer_moved(area.x + 5.0, area.y + 10.0);
    player.stage.interface.pointer_pressed();
    player.stage.interface.pointer_released();
    player.step();
    player.step();
    assert_eq!(floor(&player), Some(6.0));
}

#[test]
fn a_mark_is_written_changed_and_taken_away() {
    let mut player = Player::new(&[]);
    assert_eq!(player.open_menu(MIDDLE.0 + 20.0, MIDDLE.1), "Create Minimap Mark");
    player.click("#context-menu .face");
    assert!(player.stage.interface.is_open("map-mark"));
    player.stage.change("map-mark.text", "Depot".into());
    player.stage.change("map-mark.icon", 7_u32.into());
    player.click("#map-mark #ok");
    assert!(!player.stage.interface.is_open("map-mark"));
    let shown =
        |player: &Player| ["text", "icon", "x", "y"].map(|name| player.stage.text(&format!("minimap.marks.0.{name}")));
    assert_eq!(shown(&player), ["Depot", "7", "68", "49"]);

    // It blinks while it is new.
    let start = Instant::now();
    let lit = |player: &mut Player, after: u64| {
        player.step_at(start + std::time::Duration::from_millis(after));
        player.stage.is_true("minimap.marks.0.new")
    };
    let seen: Vec<_> = [100, 700, 1100].map(|after| lit(&mut player, after)).into();
    assert!(seen.contains(&true) && seen.contains(&false));
    assert!(!lit(&mut player, 15_100) && player.map.notes.wake_at().is_none());

    // From anywhere on its picture. Giving up changes nothing.
    assert_eq!(player.open_menu(MIDDLE.0 + 23.0, MIDDLE.1 - 3.0), "Edit Minimap Mark");
    player.click("#context-menu .face");
    assert_eq!(player.stage.text("map-mark.text"), "Depot");
    player.stage.change("map-mark.text", "Other".into());
    player.click("#map-mark #cancel");
    assert_eq!(shown(&player)[0], "Depot");
    // A click on it goes to its tile.
    player.press(MIDDLE.0 + 23.0, MIDDLE.1 - 3.0);
    assert!(matches!(player.release().0, Some(Order::Path(steps)) if steps == [Way::East; 8]));

    player.open_menu(MIDDLE.0 + 20.0, MIDDLE.1);
    let last = player.stage.value("menu.entries.1.id").to_string();
    player.stage.close("context-menu");
    assert_eq!(last, "1");
    let Seen { explored, marks } = player.map.seen.as_mut().unwrap();
    player.map.notes.choose(1, marks, explored, &mut player.stage, Instant::now());
    player.step();
    assert_eq!(shown(&player)[0], "");

    // The server can write one.
    player.hear(&Message::MapMark { at: HOME, icon: 3, text: "Quest".into() });
    player.step();
    assert_eq!(shown(&player)[..2], ["Quest", "3"]);
    player.map.close(&mut player.stage);
    assert!(!player.stage.interface.is_open("minimap") && player.stage.value("minimap") == Value::Nil);
}

#[test]
fn the_day_goes_around() {
    // The image begins at noon, and the edge of the compass covers its first six pixels.
    assert_eq!([(12, 0), (0, 0), (18, 0), (11, 59)].map(day_offset), [6.0, 68.0, 37.0, 130.0]);
}
