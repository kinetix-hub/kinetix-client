// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bars in the real windows, pressed by the mouse and by the keys, over an empty map.

use kinetix_assets::Appearances;
use kinetix_core::Position;
use kinetix_protocol::{Aim, Carried, Greeting, Item, Order, Spot, Thing, Tile};
use kinetix_render::Rect;
use kinetix_state::State;

mod arrivals;
mod keys_page;
mod options;

use super::board::{Action, How, Toward};
use super::*;
use crate::arguments::Arguments;
use crate::fight::Fight;
use crate::map::Sight;
use crate::split::Split;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const HOME: Position = Position { x: 100, y: 100, z: 7 };
const OWN: u32 = 1;
const POTION: u16 = 266;

const SPELLS: &str = r#"[
    {"spellid": 1, "name": "Light Healing", "formulaWithoutParams": "exura", "parameterHints": null,
     "spellGroupPrimary": "SPELLGROUP_HEALING", "spellGroupSecondary": "SPELLGROUP_NONE", "iconIndex": 5,
     "isRune": false, "runeParams": {}, "minimumCasterLevel": 8, "castCostMana": 20, "castCostSoulPoints": 0,
     "cooldownSelf": 1, "crossHairTarget": false},
    {"spellid": 20, "name": "Find Person", "formulaWithoutParams": "exiva", "parameterHints": "\"name\"",
     "spellGroupPrimary": "SPELLGROUP_SUPPORT", "spellGroupSecondary": "SPELLGROUP_NONE", "iconIndex": 9,
     "isRune": false, "runeParams": {}, "minimumCasterLevel": 8, "castCostMana": 20, "castCostSoulPoints": 0,
     "cooldownSelf": 2, "crossHairTarget": false},
    {"spellid": 88, "name": "Energy Strike", "formulaWithoutParams": "exori vis", "parameterHints": null,
     "spellGroupPrimary": "SPELLGROUP_ATTACK", "spellGroupSecondary": "SPELLGROUP_NONE", "iconIndex": 28,
     "isRune": false, "runeParams": {}, "minimumCasterLevel": 12, "castCostMana": 20, "castCostSoulPoints": 0,
     "cooldownSelf": 2, "crossHairTarget": false, "aimattarget": true},
    {"spellid": 90, "name": "Far Storm", "formulaWithoutParams": "exevo far", "parameterHints": null,
     "spellGroupPrimary": "SPELLGROUP_ATTACK", "spellGroupSecondary": "SPELLGROUP_NONE", "iconIndex": 30,
     "isRune": false, "runeParams": {}, "minimumCasterLevel": 12, "castCostMana": 20, "castCostSoulPoints": 0,
     "cooldownSelf": 2, "crossHairTarget": true}
]"#;

struct Flat;

impl Sight for Flat {
    fn tile_at(&self, at: Point, room: Rect, _: &dyn Fn(Position) -> bool) -> Option<Position> {
        HOME.moved(((at.x - room.x) / 32.0) as i32, ((at.y - room.y) / 32.0) as i32, 0)
    }
}

struct Client {
    bars: ActionBars,
    stage: Stage,
    state: State,
    files: Appearances,
    hands: Hands,
    fight: Fight,
    split: Split,
    layouts: Layouts,
}

/// "1.5" is a button, and "1.5.2" the second of its actions.
fn slot(text: &str) -> Slot {
    let numbers: Vec<u8> = text.split('.').map(|number| number.parse().unwrap()).collect();
    Slot { part: numbers.get(2).map(|part| part - 1), ..Slot::new(numbers[0], numbers[1]) }
}

fn say(text: &str, toward: Toward) -> Option<Action> {
    Action::say(text, true, toward)
}

const NONE: Keys = Keys { shift: false, ctrl: false, alt: false };

impl Client {
    fn new() -> Self {
        Self::sized(1366, 768)
    }

    fn sized(width: u32, height: u32) -> Self {
        let given = ["--root", PROJECT, "--language", "en"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(width, height, 1.0);
        for data in [DATA, WAITING, "assign"] {
            stage.change(data, Value::Nil);
        }
        let mut new = Self {
            bars: ActionBars { spells: Spells::read(SPELLS).unwrap().into(), ..ActionBars::default() },
            stage,
            state: State::default(),
            files: Appearances::read(&[]).unwrap(),
            hands: Hands::default(),
            fight: Fight::default(),
            split: Split::default(),
            layouts: Layouts::default(),
        };
        new.hear(Message::Greeting(Greeting {
            player: OWN,
            beat: 50,
            speed: [857.36, 261.29, -4795.01],
            changes_pvp_frame: false,
            has_expert_mode: false,
            store_images: String::new(),
            coins_in_a_pack: 25,
            chooses_who_finds: false,
        }));
        let tiles = (0..4).map(|x| Tile {
            at: HOME.moved(x, 0, 0).unwrap(),
            things: vec![Thing::Item(Item { id: 1, ..Item::default() })],
        });
        new.hear(Message::Map { center: HOME, tiles: tiles.collect() });
        new.split.open(&mut new.stage, &new.layouts);
        new.bars.open(&mut new.stage, &new.layouts);
        new.stage.change("chat-input", Value::map([("mode", "on".into()), ("text", "".into())]));
        new.stage.open_window("chat");
        for _ in 0..3 {
            new.step();
        }
        new
    }

    fn hear(&mut self, message: Message) {
        self.state.apply(&message, &|_| false).unwrap();
        self.bars.hear(&message, Instant::now());
    }

    fn put(&mut self, place: &str, action: Option<Action>) {
        self.bars.board.put(slot(place), action);
        self.bars.is_stale = true;
        self.step();
    }

    fn step(&mut self) -> Vec<Order> {
        self.step_at(Instant::now())
    }

    fn step_at(&mut self, now: Instant) -> Vec<Order> {
        self.stage.update();
        let requests = std::mem::take(&mut self.stage.requests);
        for command in requests {
            if let kinetix_script::Command::Game(command) = command {
                self.obey(command);
            }
        }
        let room = self.stage.map_place();
        let reach = Reach { view: &Flat, state: &self.state, files: &self.files, fight: &self.fight, room };
        self.bars.update(now, &reach, &mut self.hands, &mut self.stage, &self.layouts);
        let orders = self.hands.update(&reach, &mut self.stage);
        self.split.update(now, &mut self.stage, &self.layouts);
        self.stage.update();
        self.stage.paint(|_| {});
        orders
    }

    fn obey(&mut self, command: kinetix_script::GameCommand) {
        let room = self.stage.map_place();
        let reach = Reach { view: &Flat, state: &self.state, files: &self.files, fight: &self.fight, room };
        match command {
            kinetix_script::GameCommand::Assign(answer) => {
                self.bars.answer(answer, &reach, &mut self.stage, &self.layouts);
            }
            kinetix_script::GameCommand::Hotkeys(step) => {
                self.bars.change_hotkeys(step, &reach, &mut self.stage, &self.layouts);
            }
            kinetix_script::GameCommand::ChooseObject => self.bars.choose_object(&mut self.hands, &mut self.stage),
            _ => {}
        }
    }

    /// The middle of a button that is on the screen.
    fn at(&self, place: &str) -> Point {
        let slot = slot(place);
        let (side, bar, seen) = Side::ALL
            .into_iter()
            .find_map(|side| {
                let seen = &self.bars.seen.get(&side)?.bars;
                let bar = seen.iter().position(|bar| bar.number == slot.bar)?;
                Some((side, bar as f32, &seen[bar]))
            })
            .unwrap();
        let along = 19.0 + 36.0 * f32::from(slot.button - seen.first - 1) + 17.0;
        let across = 36.0 * bar + 17.0;
        let area = |selector: &str| self.stage.interface.area(selector).unwrap();
        match side {
            Side::Bottom => {
                let area = area("#action-bars");
                Point { x: area.x + along, y: area.y + 2.0 + across }
            }
            Side::Left => Point { x: area("#map").x + across, y: area("#map").y + along },
            Side::Right => {
                let area = area("#map");
                Point { x: area.x + area.width - 34.0 + across, y: area.y + along }
            }
        }
    }

    fn go(&mut self, at: Point) {
        self.stage.interface.pointer_moved(at.x, at.y);
        let room = self.stage.map_place();
        let reach = Reach { view: &Flat, state: &self.state, files: &self.files, fight: &self.fight, room };
        self.hands.moved(at, &reach, &mut self.stage);
        self.bars.moved(at, &mut self.stage);
    }

    fn down(&mut self, button: Mouse) {
        let room = self.stage.map_place();
        let reach = Reach { view: &Flat, state: &self.state, files: &self.files, fight: &self.fight, room };
        self.bars.press(button, &self.hands, &self.stage);
        self.hands.press(button, &reach, &self.stage);
        match button {
            Mouse::Left => self.stage.interface.pointer_pressed(),
            Mouse::Right => self.stage.interface.pointer_pressed_right(),
        }
    }

    fn up(&mut self, button: Mouse) -> Vec<Order> {
        match button {
            Mouse::Left => self.stage.interface.pointer_released(),
            Mouse::Right => self.stage.interface.pointer_released_right(),
        }
        let room = self.stage.map_place();
        let reach = Reach { view: &Flat, state: &self.state, files: &self.files, fight: &self.fight, room };
        self.hands.release(button, &reach, &mut self.stage);
        if let Some(object) = self.hands.dropped.take() {
            self.bars.receive(object, &reach, &mut self.stage);
        }
        self.bars.release(button, &reach, &mut self.hands, &mut self.stage, &self.layouts);
        self.step()
    }

    fn click(&mut self, button: Mouse, at: Point) -> Vec<Order> {
        self.go(at);
        self.down(button);
        self.up(button)
    }

    fn press(&mut self, code: KeyCode, held: Keys) -> (bool, Vec<Order>) {
        let room = self.stage.map_place();
        let reach = Reach { view: &Flat, state: &self.state, files: &self.files, fight: &self.fight, room };
        let press = Press { code, held, is_new: true };
        let is_used = self.bars.key(press, &reach, &mut self.hands, &mut self.stage, &self.layouts);
        (is_used == Heard::Bars, self.step())
    }

    fn drag(&mut self, from: &str, to: &str) {
        self.go(self.at(from));
        self.down(Mouse::Left);
        self.go(self.at(to));
        self.step();
        self.up(Mouse::Left);
    }

    /// The texts of the menu, with "-" where there is a line.
    fn menu(&self) -> Vec<String> {
        let entries = (0..12).map(|number| self.stage.value(&format!("menu.entries.{number}")));
        let entries = entries.take_while(|entry| *entry != Value::Nil).enumerate();
        entries.map(|(number, _)| self.stage.text(&format!("menu.entries.{number}.text"))).collect()
    }

    fn choose(&mut self, place: &str, entry: &str) {
        self.click(Mouse::Right, self.at(place));
        let entries = self.menu();
        let above = entries.iter().position(|text| text == entry).unwrap_or_else(|| panic!("{entry}: {entries:?}"));
        let menu = self.stage.interface.area("#context-menu").unwrap();
        // A separator is lower than the others, and only comes before the last one.
        let is_last = entries[..above].iter().any(String::is_empty);
        let y = if is_last { menu.height - 12.0 } else { 12.0 + 19.0 * above as f32 };
        self.click(Mouse::Left, Point { x: menu.x + 20.0, y: menu.y + y });
        self.step();
    }

    fn act(&mut self, selector: &str) {
        self.stage.click(selector).unwrap_or_else(|| panic!("{selector}"));
        self.step();
        self.step();
    }

    fn face(&self, place: &str, field: &str) -> Value {
        let slot = slot(place);
        let bar = self.bars.board.bars(Side::of(slot.bar)).iter().position(|&bar| bar == slot.bar).unwrap();
        let side = Side::of(slot.bar).name();
        let first = self.stage.number(&format!("actions.{side}.bars.{bar}.first")).unwrap() as u8;
        self.stage.value(&format!("actions.{side}.bars.{bar}.buttons.{}.{field}", slot.button - 1 - first))
    }
}

#[test]
fn the_bars_take_their_room_at_every_size() {
    for (width, height) in [(1024, 600), (1366, 768), (2560, 1440)] {
        let client = Client::sized(width, height);
        let area = |selector: &str| client.stage.interface.area(selector).unwrap();
        let taken = client.stage.taken;
        assert_eq!((area("#action-bars").height, area(".left").width, area(".right").width), {
            (taken.below, taken.left, taken.right)
        });
        let ends = [("#action-bars", "#action-bars .bars .ends"), (".left", ".left .ends"), (".right", ".right .ends")];
        for (whole, end) in ends {
            assert!(client.stage.interface.area(end).is_some(), "{whole} has no {end}");
        }
        // The map is between the bars, and the chat keeps its place.
        let map = client.stage.map_place();
        assert!(map.x >= area(".left").x + taken.left && map.x + map.width <= area(".right").x, "{map:?}");
        assert!(area("#chat").y >= area("#action-bars").y + taken.below);
        assert!(area("#chat").y + area("#chat").height <= height as f32 + 0.5);
        for side in Side::ALL {
            let seen = &client.bars.seen[&side].bars[0];
            assert!(usize::from(seen.last()) < 50, "{side:?} at {width}x{height}");
            // The last button that is seen is before the end of the bar.
            let last = client.at(&format!("{}.{}", seen.number, 50 - seen.last()));
            let game = area("#game");
            let end = if side == Side::Bottom { 17.0 + 19.0 } else { 17.0 };
            let is_inside = last.x + end <= game.x + game.width && last.y < area("#action-bars").y + taken.below;
            assert!(is_inside, "{side:?} {last:?}");
        }
    }
}

#[test]
fn a_spell_is_cast_where_it_was_chosen() {
    let mut client = Client::new();
    let cast = |words: &str, aim| vec![Order::Cast { words: words.into(), aim }];
    client.put("1.1", say("exura", Toward::Ahead));
    assert_eq!(client.click(Mouse::Left, client.at("1.1")), cast("exura", Aim::Ahead));
    client.put("4.1", say("exori vis", Toward::Target));
    assert_eq!(client.click(Mouse::Left, client.at("4.1")), cast("exori vis", Aim::Target));
    // One that needs a place waits for it.
    client.put("7.2", say("exevo far", Toward::Crosshair));
    assert_eq!(client.click(Mouse::Left, client.at("7.2")), []);
    let map = client.stage.map_place();
    let tile = Point { x: map.x + 40.0, y: map.y + 16.0 };
    assert_eq!(client.click(Mouse::Left, tile), cast("exevo far", Aim::Chosen(HOME.moved(1, 0, 0).unwrap())));
    // By its key, it goes to where the pointer already is.
    client.put("1.2", say("exevo far", Toward::Cursor));
    assert_eq!(client.press(KeyCode::F2, NONE).1, cast("exevo far", Aim::Pointed(HOME.moved(1, 0, 0).unwrap())));
    client.put("1.2", say("exevo far", Toward::Own));
    assert_eq!(client.press(KeyCode::F2, NONE).1, cast("exevo far", Aim::Own));
    client.put("1.2", say("exevo far", Toward::Target));
    // Nobody is attacked, and the server gives it to the own character.
    assert_eq!(client.press(KeyCode::F2, NONE), (true, cast("exevo far", Aim::Target)));
}

#[test]
fn a_thing_is_used_from_wherever_it_is() {
    let mut client = Client::new();
    let what = kinetix_protocol::Target { spot: Spot::Worn(0), id: POTION };
    let mut uses = |how| {
        client.put("1.1", Some(Action::Use { id: POTION, tier: 0, how }));
        client.press(KeyCode::F1, NONE).1
    };
    assert_eq!(uses(How::Own), [Order::UseOn { what, creature: OWN }]);
    assert_eq!(uses(How::Use), [Order::Use { what, window: 0 }]);
    assert_eq!(uses(How::Equip), [Order::Equip { id: POTION, tier: None }]);
    assert_eq!(uses(How::Target), [], "nobody is attacked");
    assert_eq!(client.face("1.1", "dim"), true.into());
    client.hear(Message::Belongings(vec![Carried { id: POTION, tier: 0, amount: 12 }]));
    client.step();
    assert_eq!((client.face("1.1", "dim"), client.face("1.1", "count")), (false.into(), "12".into()));
}

#[test]
fn a_text_is_said_or_left_to_be_finished() {
    let mut client = Client::new();
    client.put("1.3", say("bank all", Toward::Ahead));
    assert_eq!(client.press(KeyCode::F3, NONE), (true, Vec::new()));
    assert_eq!(std::mem::take(&mut client.bars.said), ["bank all"]);
    client.put("1.3", Action::say("exiva \"Ana", false, Toward::Ahead));
    client.press(KeyCode::F3, NONE);
    assert_eq!(client.stage.text("chat-input.text"), "exiva \"Ana");
    assert!(client.bars.said.is_empty());
}

#[test]
fn a_text_leaves_the_first_line_to_the_key_and_stays_in_the_middle() {
    for text in ["viva a barra", "oi"] {
        let mut client = Client::new();
        client.bars.board.buttons.clear();
        client.put("1.8", say(text, Toward::Ahead));
        client.step();
        let area = |name: &str| client.stage.interface.area(name).unwrap();
        // Two lines of ten pixels.
        let (room, letters) = (area("action-face > .text"), area("action-face > .text > .low > label"));
        assert_eq!(letters.height, 20.0, "{text}: one line in the middle, or two below the key");
        assert_eq!(letters.bottom(), room.bottom(), "{text}");
        let sides = (letters.x - room.x) - (room.x + room.width - letters.x - letters.width);
        assert!(sides.abs() <= 1.0, "{text}: {sides}");
    }
}

#[test]
fn a_key_that_is_held_goes_on_until_it_is_let_go() {
    let mut client = Client::new();
    client.put("1.1", say("exura", Toward::Ahead));
    let start = Instant::now();
    assert_eq!(client.press(KeyCode::F1, NONE).1.len(), 1);
    assert_eq!(client.step_at(start + Duration::from_millis(300)), []);
    assert_eq!(client.step_at(start + Duration::from_millis(700)).len(), 1);
    // While it waits, nothing more is asked.
    client.hear(Message::SpellWaits { spell: 1, time: 5000 });
    assert_eq!(client.step_at(start + Duration::from_millis(1300)), []);
    client.bars.key_released(KeyCode::F1);
    assert_eq!(client.step_at(start + Duration::from_secs(9)), []);
}

#[test]
fn the_time_that_is_left_is_seen_and_goes_away() {
    let mut client = Client::new();
    client.put("1.1", say("exura", Toward::Ahead));
    client.hear(Message::SpellWaits { spell: 1, time: 10_000 });
    client.hear(Message::GroupWaits { group: 2, time: 1000 });
    client.step();
    assert!(client.face("1.1", "wait").number().is_some_and(|wait| wait >= 95.0));
    assert!(matches!(client.face("1.1", "left"), Value::Text(left) if left.starts_with("9.") || left == "10.0"));
    assert_eq!(client.stage.number("cooldowns.spells.0.icon"), Some(5.0));
    assert!(client.stage.number("cooldowns.groups.1.percent").is_some());
    assert!(client.bars.wake_at().is_some());
    client.step_at(Instant::now() + Duration::from_secs(11));
    assert_eq!((client.face("1.1", "wait"), client.face("1.1", "left")), (Value::Nil, Value::Nil));
    assert_eq!(client.stage.value("cooldowns.spells.0"), Value::Nil);
    assert_eq!(client.bars.wake_at(), None, "nothing is done while nothing waits");
}

#[test]
fn of_many_actions_the_first_that_can_be_is_done() {
    let mut client = Client::new();
    client.put("1.5", say("exura", Toward::Ahead));
    client.choose("1.5", "Assign Multi-Action");
    assert_eq!(client.bars.opened, Some(slot("1.5")));
    client.put("1.5.2", say("exori vis", Toward::Ahead));
    let words = |orders: Vec<Order>| match orders.as_slice() {
        [Order::Cast { words, .. }] => words.clone(),
        other => format!("{other:?}"),
    };
    assert_eq!(words(client.press(KeyCode::F5, NONE).1), "exura");
    client.hear(Message::SpellWaits { spell: 1, time: 60_000 });
    client.step();
    assert_eq!(words(client.press(KeyCode::F5, NONE).1), "exori vis");
    assert_eq!(client.face("1.5", "icon"), 28_u32.into());
    client.hear(Message::SpellWaits { spell: 88, time: 60_000 });
    client.step();
    assert_eq!(client.press(KeyCode::F5, NONE).1, [], "all of them wait");
    // The list is over the button, and what is in it only has a menu.
    let list = client.stage.interface.area("action-list > .list").unwrap();
    let button = client.at("1.5");
    assert_eq!((list.y + list.height, list.x + list.width), (button.y - 17.0, button.x + 17.0 + 4.0));
    let first = Point { x: list.x + list.width - 22.0, y: list.y + list.height - 22.0 };
    client.go(first);
    assert_eq!(client.bars.under(&client.stage), Some(slot("1.5.1")));
    assert_eq!(client.click(Mouse::Left, first), []);
    client.click(Mouse::Right, first);
    assert_eq!(
        client.menu(),
        ["Edit Spell", "Assign Object", "Assign Text", "Assign Passive Ability", "", "Clear Action"]
    );
    client.stage.close("context-menu");
    client.choose("1.5", "Close Multi-Action");
    assert_eq!(client.bars.opened, None);
}

#[test]
fn actions_change_places_unless_the_bars_are_locked() {
    let mut client = Client::new();
    let (one, other) = (say("exura", Toward::Ahead), say("hi", Toward::Ahead));
    client.put("1.1", one.clone());
    client.put("4.2", other.clone());
    client.drag("1.1", "4.2");
    assert_eq!(client.bars.board.action(slot("4.2")), one.as_ref());
    assert_eq!(client.bars.board.action(slot("1.1")), other.as_ref());
    assert_eq!((client.bars.said.len(), client.stage.value(CARRIED)), (0, Value::Nil));
    client.act(".left action-lock");
    assert!(client.bars.board.locked.contains(&Side::Left));
    client.drag("1.1", "4.2");
    client.drag("4.2", "1.1");
    assert_eq!(client.bars.board.action(slot("4.2")), one.as_ref());
    // Out of the bars, it goes back.
    client.go(client.at("1.1"));
    client.down(Mouse::Left);
    let map = client.stage.map_place();
    client.go(Point { x: map.x + 200.0, y: map.y + 100.0 });
    assert!(client.stage.is_true(CARRIED));
    client.up(Mouse::Left);
    assert_eq!(client.bars.board.action(slot("1.1")), other.as_ref());
}

#[test]
fn a_bar_is_walked_through_by_its_ends() {
    let mut client = Client::new();
    client.put("1.50", say("the last", Toward::Ahead));
    let last = client.bars.seen[&Side::Bottom].bars[0].last();
    assert!(last > 0);
    let ends = client.stage.interface.area("#action-bars .bars .buttons").unwrap();
    let end = Point { x: ends.x + ends.width + 8.0, y: ends.y + 25.0 };
    client.click(Mouse::Left, end);
    client.step();
    assert_eq!(client.bars.board.first.get(&1), Some(&last));
    assert_eq!(client.face("1.50", "text"), "the last".into());
    client.click(Mouse::Left, client.at("1.50"));
    assert_eq!(client.bars.said, ["the last"]);
    client.click(Mouse::Left, Point { x: ends.x - 10.0, y: ends.y + 8.0 });
    client.step();
    assert_eq!(client.bars.board.first.get(&1), Some(&(last - 1)));
}

#[test]
fn a_spell_a_text_and_a_key_are_chosen_in_their_windows() {
    let mut client = Client::new();
    client.hear(Message::Spells(vec![1, 88]));
    client.choose("1.4", "Assign Spell");
    assert!(client.stage.interface.is_open("assign-spell"));
    let listed = |client: &Client| {
        let names = (0..4).map(|number| client.stage.text(&format!("assign.spells.{number}.name")));
        names.filter(|name| !name.is_empty()).collect::<Vec<_>>()
    };
    assert_eq!(listed(&client), ["Energy Strike", "Light Healing"]);
    client.stage.change("assign.known", false.into());
    client.stage.change("assign.search", "fi".into());
    client.step();
    client.step();
    assert_eq!(listed(&client), ["Find Person"]);
    client.stage.change("assign.chosen", 20_u32.into());
    client.stage.change("assign.parameter", "Ana".into());
    client.step();
    client.act("#ok");
    assert!(!client.stage.interface.is_open("assign-spell"));
    assert!(matches!(client.bars.board.action(slot("1.4")), Some(Action::Say { text, .. }) if text == "exiva \"Ana\""));

    client.choose("1.4", "Assign Text");
    client.stage.change("assign.text", "hello".into());
    client.step();
    let room = Rect::default();
    let reach = Reach { view: &Flat, state: &client.state, files: &client.files, fight: &client.fight, room };
    let press = |code, held| Press { code, held, is_new: true };
    let enter = press(KeyCode::Enter, NONE);
    assert_eq!(client.bars.key(enter, &reach, &mut client.hands, &mut client.stage, &client.layouts), Heard::Bars);
    assert_eq!(client.bars.board.action(slot("1.4")), say("hello", Toward::Ahead).as_ref());

    client.choose("1.4", "Edit Hotkey");
    let with_ctrl = Keys { ctrl: true, ..NONE };
    assert!(client.press(KeyCode::KeyV, with_ctrl).0);
    assert!(!client.stage.is_true("assign.ready"), "writing always has it");
    client.press(KeyCode::F1, with_ctrl);
    assert_eq!(client.stage.text("assign.key"), "Ctrl+F1");
    client.act("#ok");
    assert_eq!(client.bars.said, [""; 0]);
    client.press(KeyCode::F4, NONE);
    client.press(KeyCode::F1, with_ctrl);
    assert_eq!(client.bars.said, ["hello"], "the one that it had is not its any more");
}

#[test]
fn what_is_let_go_over_a_button_is_used_by_it() {
    let mut client = Client::new();
    client.go(client.at("2.3"));
    let room = Rect::default();
    let reach = Reach { view: &Flat, state: &client.state, files: &client.files, fight: &client.fight, room };
    client.bars.receive((POTION, 0), &reach, &mut client.stage);
    client.step();
    client.step();
    assert!(client.stage.interface.is_open("assign-object"));
    assert_eq!(client.stage.number("assign.thing.id"), Some(POTION.into()));
    // Another one can be pointed at instead, and nothing there leaves the one that was.
    client.act("#choose");
    assert!(
        !client.stage.interface.is_open("assign-object") && client.hands.is_choosing(crate::stage::Asker::ActionBars)
    );
    client.hands.let_go(&mut client.stage);
    client.step();
    client.step();
    assert!(client.stage.interface.is_open("assign-object"));
    client.act("#ok");
    assert!(matches!(client.bars.board.action(slot("2.3")), Some(Action::Use { id: POTION, .. })));
}

#[test]
fn nothing_of_a_character_stays_for_the_next() {
    let mut client = Client::new();
    client.put("1.1", say("exura", Toward::Ahead));
    client.hear(Message::SpellWaits { spell: 1, time: 10_000 });
    client.step();
    client.bars.close(&mut client.stage);
    assert_eq!((client.stage.value(DATA), client.stage.value(WAITING)), (Value::Nil, Value::Nil));
    assert_eq!(client.stage.taken, crate::stage::Taken::default());
    assert!(client.bars.board.action(slot("1.1")).is_none() && client.bars.waits.is_empty());
    assert!(client.bars.spells.get(1).is_some(), "the list of spells is of the game");
}

#[test]
fn letters_are_still_of_the_field_where_one_types() {
    let mut client = Client::new();
    client.put("1.1", say("hi", Toward::Ahead));
    assert!(!client.press(KeyCode::KeyA, NONE).0 && !client.press(KeyCode::F9, NONE).0, "nothing is there");
    client.stage.open_window("options");
    client.step();
    if client.stage.interface.keyboard() == kinetix_ui::Keyboard::Interface {
        assert!(!client.press(KeyCode::F1, NONE).0);
    }
}
