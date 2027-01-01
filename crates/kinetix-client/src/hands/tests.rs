// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The mouse over a small piece of the map and over what the character wears, in the real windows.

use kinetix_protocol::{CREATURE, Container, Creature, Greeting, Item, Kind, Message, Outfit, Thing, Tile};
use kinetix_render::Rect;

mod looting;
mod storing;
mod trading;

use super::*;
use crate::arguments::Arguments;
use crate::containers::Containers;
use crate::inventory::Inventory;
use crate::layouts::Layouts;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const HOME: Position = Position { x: 100, y: 100, z: 7 };
const OWN: u32 = 1;
const RAT: u32 = 2;

const GROUND: u16 = 1;
const COINS: u16 = 2;
const ROPE: u16 = 3;
const BAG: u16 = 4;
const WALL: u16 = 5;
const SWORD: u16 = 6;
const POOL: u16 = 7;
const LEVER: u16 = 8;
const CORPSE: u16 = 9;

/// By number: ground, pile, usable, forced, used with, blocks, fixed and taken are `field, 1`.
fn files() -> Appearances {
    let object = |id: u16, fields: &[u8]| {
        let flags: Vec<u8> = fields
            .iter()
            .flat_map(|&field| match field {
                1 => vec![0x0A, 2, 8, 100],
                36 => vec![0xA2, 2, 4, 8, 15, 16, id as u8],
                16.. => vec![(field << 3) | 0x80, field >> 4, 1],
                _ => vec![field << 3, 1],
            })
            .collect();
        let picture = [0x12, 4, 0x1A, 2, 40, 1];
        let inside = [&[8, id as u8][..], &picture, &[0x1A, flags.len() as u8], &flags].concat();
        [vec![0x0A, inside.len() as u8], inside].concat()
    };
    let all = [
        object(GROUND, &[1, 14]),
        object(COINS, &[6, 18, 36]),
        object(ROPE, &[7, 9, 18]),
        object(BAG, &[5, 7, 18]),
        object(WALL, &[3, 13, 14]),
        object(SWORD, &[18, 36]),
        object(POOL, &[12]),
        object(LEVER, &[3, 7, 8, 14]),
        object(CORPSE, &[5, 7, 18, 42]),
    ];
    Appearances::read(&all.concat()).unwrap()
}

/// Each tile is 32 pixels, and the first one is `HOME`.
struct Flat;

impl Sight for Flat {
    fn tile_at(&self, at: Point, room: Rect, _: &dyn Fn(Position) -> bool) -> Option<Position> {
        let tile = |at: f32, start: f32| ((at - start) / 32.0) as i32;
        HOME.moved(tile(at.x, room.x), tile(at.y, room.y), 0)
    }
}

struct Player {
    stage: Stage,
    state: State,
    files: Appearances,
    hands: Hands,
    fight: Fight,
    inventory: Inventory,
    containers: Containers,
}

fn item(id: u16, amount: u8) -> Item {
    Item { id, amount, ..Item::default() }
}

fn creature(id: u32, name: &str) -> Thing {
    Thing::Creature(Box::new(Creature {
        id,
        new: Some((name.into(), 0, 0)),
        kind: if id == OWN { Kind::Player(4) } else { Kind::Monster },
        health: 100,
        direction: kinetix_core::Direction::South,
        outfit: Outfit::default(),
        light: (0, 0),
        speed: 200,
        icons: Vec::new(),
        echo: None,
        skull: 0,
        shield: 0,
        bubble: 0,
        frame: 0xFF,
        blocks: true,
    }))
}

impl Player {
    /// A line of tiles from the one of the character, with these things over the ground.
    fn new(preset: &str, tiles: Vec<Vec<Thing>>) -> Self {
        let given = ["--root", PROJECT].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        for window in ["skills", "options"] {
            stage.close(window);
        }
        stage.change("options.mouse", preset.into());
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
        let tiles = (0..)
            .zip([vec![creature(OWN, "Ana")]].into_iter().chain(tiles))
            .map(|(x, things)| Tile {
                at: HOME.moved(x, 0, 0).unwrap(),
                things: [Thing::Item(item(GROUND, 0))].into_iter().chain(things).collect(),
            })
            .collect();
        let mut new = Self {
            stage,
            state: State::default(),
            files: files(),
            hands: Hands::default(),
            fight: Fight::default(),
            inventory: Inventory::default(),
            containers: Containers::default(),
        };
        new.hear(Message::Greeting(greeting));
        new.hear(Message::Map { center: HOME, tiles });
        new.inventory.open(&mut new.stage, &Layouts::default());
        new.stage.change("containers", kinetix_ui::Value::Nil);
        new.containers.open(&mut new.stage, &Layouts::default());
        new.step();
        new
    }

    fn hear(&mut self, message: Message) {
        self.state.apply(&message, &|_| false).unwrap();
    }

    fn fill(&mut self, window: u8, has_parent: bool, items: Vec<Item>) {
        let bag = Container {
            window,
            item: item(BAG, 0),
            name: "Bag".into(),
            capacity: 8,
            has_parent,
            can_change: true,
            total: items.len() as u16,
            items,
            ..Container::default()
        };
        self.hear(Message::Container(Box::new(bag)));
        self.step();
        self.step();
    }

    /// The middle of a place of the container, that has lines of four.
    fn inside(&self, window: u8, slot: u8) -> Point {
        let area = self.stage.interface.window_area(&format!("container#{window}")).unwrap();
        let (column, line) = (f32::from(slot % 4), f32::from(slot / 4));
        Point { x: area.x + 28.0 + 37.0 * column, y: area.y + 36.0 + 37.0 * line }
    }

    fn wear(&mut self, slot: u8, item: Item) {
        self.hear(Message::Worn { slot, item: Some(item) });
        self.step();
    }

    /// One turn of the window. Returns what was asked of the server.
    fn step(&mut self) -> Vec<Order> {
        let layouts = Layouts::default();
        let now = std::time::Instant::now();
        self.inventory.update(now, &self.state, &self.files, &mut self.stage, &layouts);
        let closed = self.containers.update(&self.state, &self.files, &mut self.stage, &layouts);
        assert_eq!(closed, []);
        self.stage.update();
        let orders = self.with(|hands, reach, stage| hands.update(reach, stage));
        self.stage.update();
        self.stage.paint(|_| {});
        orders
    }

    fn with<T>(&mut self, act: impl FnOnce(&mut Hands, &Reach<'_>, &mut Stage) -> T) -> T {
        let room = self.stage.map_place();
        let reach = Reach { view: &Flat, state: &self.state, files: &self.files, fight: &self.fight, room };
        act(&mut self.hands, &reach, &mut self.stage)
    }

    fn go(&mut self, at: Point) {
        self.stage.interface.pointer_moved(at.x, at.y);
        self.with(|hands, reach, stage| hands.moved(at, reach, stage));
    }

    fn down(&mut self, button: Button) {
        self.with(|hands, reach, stage| hands.press(button, reach, stage));
        match button {
            Button::Left => self.stage.interface.pointer_pressed(),
            Button::Right => self.stage.interface.pointer_pressed_right(),
        }
    }

    fn up(&mut self, button: Button) -> Vec<Order> {
        match button {
            Button::Left => self.stage.interface.pointer_released(),
            Button::Right => self.stage.interface.pointer_released_right(),
        }
        self.with(|hands, reach, stage| hands.release(button, reach, stage));
        self.step()
    }

    fn click(&mut self, button: Button, at: Point) -> Vec<Order> {
        self.go(at);
        self.down(button);
        self.up(button)
    }

    fn drag(&mut self, from: Point, to: Point) -> Vec<Order> {
        self.go(from);
        self.down(Button::Left);
        self.go(to);
        self.step();
        self.up(Button::Left)
    }

    fn tile(&self, x: u16) -> Point {
        let room = self.stage.map_place();
        Point { x: room.x + 16.0 + 32.0 * f32::from(x), y: room.y + 16.0 }
    }

    /// The middle of something of the windows.
    fn middle(&self, selector: &str) -> Point {
        let area = self.stage.interface.area(selector).unwrap_or_else(|| panic!("{selector}"));
        Point { x: area.x + area.width / 2.0, y: area.y + area.height / 2.0 }
    }

    /// The place of the body, in the column and the line where the official has it.
    fn slot(&self, column: f32, line: f32) -> Point {
        let area = self.stage.interface.area("#inventory .places").unwrap();
        Point {
            x: area.x + 17.0 + 37.0 * column,
            y: area.y + 17.0 + if column == 1.0 { 0.0 } else { 14.0 } + 36.0 * line,
        }
    }

    fn entries(&self) -> Vec<String> {
        let texts = self.stage.interface.texts();
        texts.into_iter().map(|text| text.to_string()).collect()
    }
}

fn on(x: u16, index: u8, id: u16) -> Target {
    Target { spot: Spot::Tile { at: Position { x: HOME.x + x, ..HOME }, index }, id }
}

fn worn(slot: u8, id: u16) -> Target {
    Target { spot: Spot::Worn(slot), id }
}

fn thing(id: u16, amount: u8) -> Thing {
    Thing::Item(item(id, amount))
}

#[test]
fn a_smart_click_does_what_makes_sense_for_each_thing() {
    let tiles = vec![
        vec![thing(LEVER, 0)],
        vec![thing(SWORD, 0), thing(BAG, 0)],
        vec![thing(BAG, 0), thing(SWORD, 0)],
        vec![thing(WALL, 0)],
        vec![thing(POOL, 0)],
        vec![creature(RAT, "Rat"), thing(BAG, 0)],
    ];
    let mut player = Player::new("smart", tiles);
    let mut click = |x| {
        let at = player.tile(x);
        player.click(Button::Left, at)
    };
    assert_eq!(click(1), [Order::Use { what: on(1, 1, LEVER), window: 0 }]);
    assert_eq!(click(2), [Order::Look(on(2, 1, SWORD))]);
    assert_eq!(click(3), [Order::Use { what: on(3, 1, BAG), window: 0 }]);
    // A wall is looked at, and one walks to where there is only the ground.
    assert_eq!(click(4).len(), 1);
    assert_eq!(click(5), []);
    assert_eq!(click(6), [Order::Attack { creature: RAT, count: 0 }]);
    assert_eq!(player.hands.walk_to, HOME.moved(5, 0, 0));
    // The menu lets everything be used, even what the files do not mark for it.
    let sword = player.tile(2);
    player.click(Button::Right, sword);
    assert!(player.entries().contains(&"Use".to_owned()), "{:?}", player.entries());
}

#[test]
fn what_is_used_with_another_thing_waits_for_it() {
    let mut player =
        Player::new("regular", vec![vec![thing(ROPE, 0)], vec![creature(RAT, "Rat")], vec![thing(COINS, 9)]]);
    player.wear(10, item(ROPE, 0));
    player.hands.held.ctrl = true;
    let (rope, rat, coins) = (player.tile(1), player.tile(2), player.tile(3));
    assert_eq!(player.click(Button::Left, rope), []);
    player.hands.held.ctrl = false;
    assert_eq!(player.click(Button::Left, rat), [Order::UseOn { what: on(1, 1, ROPE), creature: RAT }]);
    // From the inventory, by the menu.
    let hip = player.slot(2.0, 2.0);
    assert_eq!(player.click(Button::Right, hip), []);
    assert!(player.entries().contains(&"Use with ...".to_owned()), "{:?}", player.entries());
    let entry = player.middle("#context-menu .entry:even .face");
    assert_eq!(player.click(Button::Left, entry), []);
    let stop = player.middle("#stop");
    player.go(stop);
    assert_eq!(player.with(|hands, reach, stage| hands.grip(reach, stage)), Some(Grip::Refused));
    player.go(coins);
    assert_eq!(player.with(|hands, reach, stage| hands.grip(reach, stage)), Some(Grip::Aims));
    assert_eq!(player.click(Button::Left, coins), [Order::UseWith(worn(10, ROPE), on(3, 1, COINS))]);
    // The other button and Escape give up.
    player.hands.held.ctrl = true;
    player.click(Button::Left, hip);
    player.hands.held.ctrl = false;
    assert_eq!(player.click(Button::Right, coins), []);
    assert!(player.hands.aimed.is_none() && !player.hands.key(KeyCode::Escape, &mut player.stage));
}

#[test]
fn things_are_carried_between_the_map_and_the_body() {
    let mut player =
        Player::new("smart", vec![vec![thing(COINS, 40)], vec![], vec![thing(WALL, 0)], vec![creature(RAT, "Rat")]]);
    player.wear(5, item(SWORD, 0));
    let (coins, empty, wall, rat) = (player.tile(1), player.tile(2), player.tile(3), player.tile(4));
    let (hand, head) = (player.slot(2.0, 1.0), player.slot(1.0, 0.0));
    let tile = |x: u16| Spot::Tile { at: Position { x: HOME.x + x, ..HOME }, index: 0 };
    let moved = |what, to, amount| [Order::Move { what, to, amount }];
    assert_eq!(player.drag(coins, empty), moved(on(1, 1, COINS), tile(2), 40));
    assert_eq!(player.drag(coins, hand), moved(on(1, 1, COINS), Spot::Worn(5), 40));
    assert_eq!(player.drag(hand, head), moved(worn(5, SWORD), Spot::Worn(1), 1));
    assert_eq!(player.drag(hand, empty), moved(worn(5, SWORD), tile(2), 1));
    assert_eq!(player.drag(rat, empty), moved(on(4, 1, CREATURE), tile(2), 1));
    // What is fixed stays, and so does what goes nowhere.
    assert_eq!(player.drag(wall, empty), []);
    let stop = player.middle("#stop");
    assert_eq!(player.drag(coins, stop), []);
    player.hands.held.shift = true;
    assert_eq!(player.drag(coins, empty), moved(on(1, 1, COINS), tile(2), 1));
}

#[test]
fn the_place_that_receives_is_marked_only_while_something_is_carried() {
    let mut player = Player::new("smart", vec![vec![thing(SWORD, 0)]]);
    let (sword, head) = (player.tile(1), player.slot(1.0, 0.0));
    player.go(head);
    player.step();
    assert!(player.stage.interface.area("item:receives").is_none());
    player.go(sword);
    player.down(Button::Left);
    player.go(head);
    player.step();
    assert!(player.stage.interface.area("item:receives").is_some());
    assert!(player.hands.key(KeyCode::Escape, &mut player.stage));
    assert_eq!(player.up(Button::Left), []);
    assert!(player.stage.interface.area("item:receives").is_none());
}

#[test]
fn a_part_of_a_pile_is_chosen_in_a_window() {
    let mut player = Player::new("smart", vec![vec![thing(COINS, 87)], vec![]]);
    let (coins, empty) = (player.tile(1), player.tile(2));
    let to = Spot::Tile { at: Position { x: HOME.x + 2, ..HOME }, index: 0 };
    let ask = |player: &mut Player| {
        player.hands.held.ctrl = true;
        assert_eq!(player.drag(coins, empty), []);
        player.hands.held.ctrl = false;
        assert!(player.stage.interface.is_open("move-amount"));
    };
    let key = |player: &mut Player, code| {
        assert!(player.hands.key(code, &mut player.stage));
        player.step()
    };
    ask(&mut player);
    assert_eq!(player.stage.text("move-amount.chosen"), "87");
    for code in [KeyCode::Digit2, KeyCode::Numpad5, KeyCode::ArrowRight, KeyCode::PageDown] {
        assert_eq!(key(&mut player, code), []);
    }
    assert_eq!(player.stage.text("move-amount.chosen"), "16");
    let what = on(1, 1, COINS);
    assert_eq!(key(&mut player, KeyCode::Enter), [Order::Move { what, to, amount: 16 }]);
    assert!(!player.stage.interface.is_open("move-amount"));

    // With the mouse: the start of the slider is one, and the button agrees.
    ask(&mut player);
    let track = player.stage.interface.area("amount-slider .track").unwrap();
    player.click(Button::Left, Point { x: track.x + 1.0, y: track.y + 5.0 });
    assert_eq!(player.stage.text("move-amount.chosen"), "1");
    let agree = player.middle("#ok");
    player.click(Button::Left, agree);
    assert_eq!(player.stage.requests, [kinetix_script::Command::Game(kinetix_script::GameCommand::ChooseAmount(true))]);
    player.hands.choose_amount(true, &mut player.stage);
    assert_eq!(player.step(), [Order::Move { what, to, amount: 1 }]);

    // Who wants it the other way asks without Ctrl.
    player.stage.change("options.keyboard.ctrl-drags-all", true.into());
    player.step();
    player.hands.held.ctrl = true;
    assert_eq!(player.drag(coins, empty), [Order::Move { what, to, amount: 87 }]);
    player.hands.held.ctrl = false;
    assert_eq!(player.drag(coins, empty), []);
    assert_eq!(key(&mut player, KeyCode::Escape), []);
    assert!(!player.stage.interface.is_open("move-amount"));
}

#[test]
fn the_menu_has_the_entries_of_the_official_client() {
    let mut player =
        Player::new("smart", [vec![vec![thing(BAG, 0)]], vec![vec![]; 5], vec![vec![creature(RAT, "Rat")]]].concat());
    // Far enough for the menu not to be over it.
    let (bag, rat) = (player.tile(1), player.tile(7));
    player.click(Button::Right, bag);
    let entries = player.entries();
    for entry in ["Look", "(Shift)", "Open", "(Ctrl)"] {
        assert!(entries.iter().any(|text| text == entry), "{entry}: {entries:?}");
    }
    // A press outside only closes it.
    assert_eq!(player.click(Button::Left, rat), []);
    assert!(!player.stage.interface.is_open("context-menu"));
    player.click(Button::Right, rat);
    assert!(player.entries().iter().any(|text| text == "Copy Name"));
    let look = player.middle("#context-menu .face");
    assert_eq!(player.click(Button::Left, look), [Order::Look(on(7, 1, CREATURE))]);
}

#[test]
fn a_tab_to_talk_with_a_player_opens_from_the_menu() {
    let Thing::Creature(mut bento) = creature(RAT, "Bento") else { unreachable!() };
    bento.kind = Kind::Player(1);
    let mut player = Player::new("smart", [vec![vec![]; 6], vec![vec![Thing::Creature(bento)]]].concat());
    let bento = player.tile(7);
    player.click(Button::Right, bento);
    let entries = player.entries();
    assert!(entries.iter().any(|text| text == "Message to Bento"), "{entries:?}");
    let menu = player.stage.interface.area("#context-menu").unwrap();
    // Down the menu, until the one that opens it.
    for down in (4..menu.height as u32).step_by(8) {
        let at = Point { x: menu.x + 20.0, y: menu.y + down as f32 };
        player.click(Button::Right, bento);
        player.click(Button::Left, at);
        if player.hands.spoken_to.is_some() {
            break;
        }
    }
    assert_eq!(player.hands.spoken_to.as_deref(), Some("Bento"));
}

fn within(container: u8, slot: u8, id: u16) -> Target {
    Target { spot: Spot::Inside { container, slot }, id }
}

#[test]
fn things_go_in_and_out_of_containers() {
    let mut player = Player::new("smart", vec![vec![thing(COINS, 40)], vec![]]);
    player.fill(0, false, vec![item(SWORD, 0), item(COINS, 9)]);
    let (coins, empty, hand) = (player.tile(1), player.tile(2), player.slot(2.0, 1.0));
    let (first, second, free) = (player.inside(0, 0), player.inside(0, 1), player.inside(0, 3));
    let moved = |what, to, amount| [Order::Move { what, to, amount }];
    let into = |slot| Spot::Inside { container: 0, slot };
    assert_eq!(player.drag(coins, second), moved(on(1, 1, COINS), into(1), 40));
    // A place with nothing is only a part of the container.
    assert_eq!(player.drag(coins, free), moved(on(1, 1, COINS), into(255), 40));
    assert_eq!(player.drag(first, hand), moved(within(0, 0, SWORD), Spot::Worn(5), 1));
    let ground = Spot::Tile { at: Position { x: HOME.x + 2, ..HOME }, index: 0 };
    assert_eq!(player.drag(second, empty), moved(within(0, 1, COINS), ground, 9));
    assert_eq!(player.drag(first, second), moved(within(0, 0, SWORD), into(1), 1));
    assert_eq!(player.drag(first, Point { x: first.x + 10.0, ..first }), [], "it is already there");
    assert_eq!(player.drag(free, empty), [], "there is nothing to take");
}

#[test]
fn a_container_that_does_not_change_refuses() {
    let mut player = Player::new("smart", vec![vec![thing(COINS, 40)]]);
    player.fill(0, false, vec![item(SWORD, 0)]);
    let mut fixed = player.state.containers().get(0).unwrap().clone();
    fixed.can_change = false;
    player.hear(Message::Container(Box::new(fixed)));
    player.step();
    let (coins, inside) = (player.tile(1), player.inside(0, 0));
    assert_eq!(player.drag(coins, inside), []);
}

#[test]
fn a_container_opens_in_the_window_of_the_one_it_is_in() {
    let mut player = Player::new("smart", vec![vec![thing(BAG, 0)]]);
    player.fill(0, true, vec![item(BAG, 0)]);
    let (ground, inside) = (player.tile(1), player.inside(0, 0));
    assert_eq!(player.click(Button::Left, ground), [Order::Use { what: on(1, 1, BAG), window: 1 }]);
    assert_eq!(player.click(Button::Left, inside), [Order::Use { what: within(0, 0, BAG), window: 0 }]);
    let mut choose = |line: f32| {
        player.click(Button::Right, inside);
        let first = player.stage.interface.area("#context-menu .entry").unwrap();
        let at = Point { x: first.x + 20.0, y: first.y + first.height * (line + 0.5) };
        player.click(Button::Left, at)
    };
    assert_eq!(choose(1.0), [Order::Use { what: within(0, 0, BAG), window: 0 }]);
    assert_eq!(choose(2.0), [Order::Use { what: within(0, 0, BAG), window: 1 }]);
    player.click(Button::Right, inside);
    let entries = player.entries();
    for entry in ["Open in new window", "Move up"] {
        assert!(entries.iter().any(|text| text == entry), "{entry}: {entries:?}");
    }
}

#[test]
fn where_a_thing_would_go_is_marked() {
    let mut player = Player::new("smart", vec![vec![thing(COINS, 40)]]);
    player.fill(0, false, vec![item(SWORD, 0)]);
    let (coins, first, free) = (player.tile(1), player.inside(0, 0), player.inside(0, 2));
    let marker = |player: &Player| player.stage.interface.area("#container .marker").filter(|area| area.width > 0.0);
    let edge = |player: &Player| player.stage.interface.area("#container .edge").filter(|area| area.width > 0.0);
    assert!(marker(&player).is_none() && edge(&player).is_none());
    player.go(coins);
    player.down(Button::Left);
    player.go(free);
    player.step();
    // The first place, or the first free one while things stay where they are left.
    for (is_manual, slot) in [(false, 0), (true, 1)] {
        player.stage.change("layout.containers.manual", kinetix_ui::Value::Bool(is_manual));
        player.step();
        player.step();
        let (place, next) = (marker(&player).unwrap(), player.inside(0, slot));
        assert!((place.x + 17.0 - next.x).abs() < 1.0 && (place.y + 17.0 - next.y).abs() < 1.0, "{place:?} {next:?}");
    }
    assert!(edge(&player).is_some());
    player.go(first);
    player.step();
    assert!(marker(&player).is_none() && edge(&player).is_some(), "over a thing, it goes there");
    player.up(Button::Left);
    assert!(edge(&player).is_none());
}

#[test]
fn a_creature_is_attacked_followed_and_greeted() {
    let mut player = Player::new("regular", vec![vec![], vec![creature(RAT, "Rat")]]);
    let rat = player.tile(2);
    let attack = |creature| [Order::Attack { creature, count: 0 }];
    // The button that walks leaves it alone, and the key attacks.
    assert_eq!(player.click(Button::Left, rat), []);
    player.hands.held.alt = true;
    assert_eq!(player.click(Button::Left, rat), attack(RAT));
    player.fight.asked(&Order::Attack { creature: RAT, count: 1 });
    assert_eq!(player.click(Button::Left, rat), attack(0), "again, it stops");
    player.hands.held.alt = false;
    player.click(Button::Right, rat);
    let entries = player.entries();
    for entry in ["Stop Attack", "Follow", "Copy Name"] {
        assert!(entries.contains(&entry.to_owned()), "{entries:?}");
    }
    assert_eq!(player.with(|hands, reach, stage| hands.pointed(reach, stage)), None, "a menu is open");
    player.hands.key(KeyCode::Escape, &mut player.stage);
}

#[test]
fn who_has_something_to_say_is_greeted_from_near() {
    let npc = |id| match creature(id, "Alice") {
        Thing::Creature(told) => Thing::Creature(Box::new(Creature { kind: Kind::Npc, ..*told })),
        thing => thing,
    };
    let mut player = Player::new("smart", vec![vec![], vec![], vec![npc(8)], vec![npc(9)]]);
    let (near, far) = (player.tile(3), player.tile(4));
    assert_eq!(player.click(Button::Left, near), [Order::Greet(8)]);
    assert!(player.hands.refusal.is_none());
    assert_eq!(player.click(Button::Left, far), []);
    assert_eq!(player.hands.refusal, Some("You are too far away."));
    assert_eq!(player.with(|hands, reach, stage| hands.pointed(reach, stage)), Some(9));
}
