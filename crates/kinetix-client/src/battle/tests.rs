// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::Direction;
use kinetix_protocol::{Greeting, Kind, Message, News, Order, Outfit, Standing, Thing, Tile};
use kinetix_script::{Command, GameCommand};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const HOME: Position = Position { x: 100, y: 100, z: 7 };
const OWN: u32 = 1;

struct Player {
    stage: Stage,
    state: State,
    fight: Fight,
    battle: Battle,
}

fn told(id: u32, name: &str, kind: Kind, health: u8) -> kinetix_protocol::Creature {
    kinetix_protocol::Creature {
        id,
        new: Some((name.into(), 0, 0)),
        kind,
        health,
        direction: Direction::South,
        outfit: Outfit { look: 21, ..Outfit::default() },
        light: (0, 0),
        speed: 200,
        icons: Vec::new(),
        echo: None,
        skull: 0,
        shield: 0,
        bubble: 0,
        frame: 0xFF,
        blocks: true,
    }
}

impl Player {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        stage.change(DATA, Value::Nil);
        let mut new = Self { stage, state: State::default(), fight: Fight::default(), battle: Battle::default() };
        let greeting = Greeting {
            player: OWN,
            beat: 50,
            speed: [857.36, 261.29, -4795.01],
            changes_pvp_frame: false,
            has_expert_mode: true,
            store_images: String::new(),
            coins_in_a_pack: 25,
            chooses_who_finds: false,
        };
        new.hear(Message::Greeting(greeting));
        let who = [
            (0, told(OWN, "Ana", Kind::Player(4), 100)),
            (3, told(11, "Rat", Kind::Monster, 50)),
            (1, told(12, "Bento", Kind::Player(1), 100)),
            (2, told(13, "Alice", Kind::Npc, 100)),
            (9, told(14, "Cave rat", Kind::Monster, 20)),
        ];
        let tiles = who.map(|(x, creature)| Tile {
            at: HOME.moved(x, 0, 0).unwrap(),
            things: vec![Thing::Creature(Box::new(creature))],
        });
        new.hear(Message::Map { center: HOME, tiles: tiles.into() });
        new.battle.open(&mut new.stage, &Layouts::default());
        new.step();
        new
    }

    fn hear(&mut self, message: Message) {
        self.fight.hear(&message, 0);
        self.state.apply(&message, &|_| false).unwrap();
    }

    fn step(&mut self) -> Option<&'static str> {
        self.stage.update();
        let layouts = Layouts::default();
        let refusal = self.battle.update(&self.state, &self.fight, 0, &mut self.stage, &layouts);
        self.stage.update();
        refusal
    }

    fn names(&self, list: u8) -> Vec<String> {
        let row = |index: usize| self.stage.text(&format!("battle.{list}.creatures.{index}.name"));
        (0..).map(row).take_while(|name| !name.is_empty()).collect()
    }

    fn choose(&mut self, path: &str, value: Value) {
        self.stage.change(&format!("layout.battle.lists.0.{path}"), value);
        self.step();
    }

    fn click(&mut self, part: &str) -> Option<&'static str> {
        self.stage.click(part).unwrap_or_else(|| panic!("{part}"));
        self.step()
    }
}

#[test]
fn who_is_around_is_listed_in_the_order_that_was_chosen() {
    let mut player = Player::new();
    assert!(player.stage.interface.is_open("battle#0"));
    assert_eq!(player.names(0), ["Rat", "Bento", "Alice", "Cave rat"]);
    assert_eq!(player.stage.text("battle.0.creatures.3.state"), "away");
    player.choose("sort", "name".into());
    assert_eq!(player.names(0), ["Alice", "Bento", "Cave rat", "Rat"]);
    player.choose("sort", "-distance".into());
    assert_eq!(player.names(0), ["Cave rat", "Rat", "Alice", "Bento"]);
    // Who is equal stays as in the order before.
    player.choose("before", "-name".into());
    player.choose("sort", "-health".into());
    assert_eq!(player.names(0), ["Bento", "Alice", "Rat", "Cave rat"]);
    // Nobody is seen in the list after dying.
    player.hear(Message::Creature { id: 11, news: News::Health(0) });
    player.step();
    assert_eq!(player.names(0), ["Bento", "Alice", "Cave rat"]);
    assert_eq!(creature_of("battle.0.creatures.1.look", &player.stage), Some(13));
    assert_eq!(creature_of("battle.0.creatures", &player.stage), None);
}

#[test]
fn the_buttons_of_the_filters_hide_and_show() {
    let mut player = Player::new();
    assert!(player.stage.interface.area("#battle .filter").is_none());
    player.click("#battle .expand");
    assert_eq!(player.stage.text("battle.0.has-filters"), "true");
    player.click("#battle .filter");
    assert_eq!(player.names(0), ["Rat", "Alice", "Cave rat"]);
    assert_eq!(player.stage.text("battle.0.filters.0.0.hint"), "Show Players");
    player.click("#battle .filter");
    assert_eq!(player.names(0).len(), 4);
    player.choose("hidden", Value::map([("monsters", true.into()), ("knights", true.into())]));
    assert_eq!(player.names(0), ["Alice"]);
}

#[test]
fn other_lists_are_for_premium_accounts() {
    let mut player = Player::new();
    assert_eq!(player.click("#battle .add"), Some(NEEDS_PREMIUM));
    assert_eq!(player.step(), None);
    player.hear(Message::Standing(Standing { has_premium: true, vocation: 4, has_shield: true }));
    assert_eq!(player.click("#battle .add"), None);
    assert_eq!(player.names(1).len(), 4);
    // One that is closed is forgotten, but not the first.
    player.stage.close("battle#1");
    player.stage.close("battle#0");
    player.step();
    assert_eq!(player.stage.value("layout.battle.lists.1"), Value::Nil);
    assert_eq!(player.stage.text("layout.battle.lists.0.open"), "false");
    player.battle.toggle(&mut player.stage);
    player.step();
    assert!(player.stage.interface.is_open("battle#0"));
    player.battle.toggle(&mut player.stage);
    player.step();
    assert!(!player.stage.interface.is_open("battle#0"));
    let lists = (0..MOST_LISTS).map(|id| (id.to_string(), Value::map([("open", true.into())])));
    player.stage.change("layout.battle.lists", Value::Map(lists.collect()));
    player.stage.change("layout.battle.more", true.into());
    assert_eq!(player.step(), Some(TOO_MANY));
}

#[test]
fn what_makes_no_sense_in_the_file_of_the_player_is_as_in_a_new_list() {
    let mut player = Player::new();
    for value in [Value::Nil, 7_u32.into(), Value::List(vec![Value::Nil; 3])] {
        player.stage.change("layout.battle", value);
        player.step();
        assert_eq!(player.names(0).len(), 4);
    }
    player.choose("sort", "color".into());
    player.choose("name", "x".repeat(500).into());
    assert_eq!(player.stage.text("battle.0.title").len(), 64);
    assert_eq!(player.names(0)[0], "Rat");
}

#[test]
fn a_list_can_have_a_name_and_be_the_first() {
    let mut player = Player::new();
    player.hear(Message::Standing(Standing { has_premium: true, vocation: 4, has_shield: true }));
    player.click("#battle .add");
    assert!(player.stage.interface.is_open("battle#1"));
    player.stage.change("battle-name", Value::map([("number", 0_u32.into()), ("text", "Friends".into())]));
    player.stage.open_window("battle-name");
    player.step();
    player.click("#battle-name #ok");
    assert_eq!(player.stage.text("battle.0.title"), "Friends");
    player.stage.change("layout.battle.primary", 1_u32.into());
    player.step();
    assert_eq!(
        (player.stage.text("battle.0.primary"), player.stage.text("battle.1.primary")),
        ("false".into(), "true".into())
    );
}

#[test]
fn the_buttons_beside_the_inventory_choose_how_one_fights() {
    let mut player = Player::new();
    player.stage.change("layout.inventory.minimized", false.into());
    player.stage.change("client.playing", true.into());
    player.stage.open_window("inventory");
    player.step();
    player.stage.requests.clear();
    let mut press = |part: &str| {
        player.click(&format!("#inventory {part}"));
        let mut orders = Vec::new();
        for command in std::mem::take(&mut player.stage.requests) {
            let Command::Game(command) = command else { panic!("{command:?}") };
            let order = player.fight.order_of(command, &player.state);
            order.iter().for_each(|order| player.fight.asked(order));
            orders.extend(order);
        }
        player.step();
        orders
    };
    let tactics = |chases, is_secure, pvp| vec![Order::Tactics(kinetix_protocol::Tactics { chases, is_secure, pvp })];
    assert_eq!(press(".chase"), tactics(true, true, 0));
    assert_eq!(press(".chase"), []);
    assert_eq!(press(".secure"), tactics(true, false, 0));
    assert_eq!(press(".expert"), []);
    assert_eq!(press(".red-fist"), tactics(true, false, 3));
    assert_eq!(press(".expert"), tactics(true, false, 0), "without the buttons it only defends itself");
}

#[test]
fn the_list_has_a_menu_and_leaves_the_creatures_to_the_client() {
    let mut player = Player::new();
    let opens = |player: &mut Player, selector: &str, up: f32| {
        let area = player.stage.interface.area(selector).unwrap();
        player.stage.interface.pointer_moved(area.x + 30.0, area.bottom() - up);
        player.stage.interface.pointer_pressed_right();
        player.stage.interface.pointer_released_right();
        player.stage.update();
        player.stage.update();
        let is_open = player.stage.interface.is_open("context-menu");
        player.stage.interface.close("context-menu");
        is_open
    };
    assert!(!opens(&mut player, "#battle .creature", 6.0));
    player.stage.change("layout.battle.lists.0.hidden.monsters", Value::Bool(true));
    player.step();
    assert!(opens(&mut player, "#battle .content", 12.0));
    assert!(!opens(&mut player, "#battle .creature", 6.0));
}

#[test]
fn a_key_goes_from_one_target_to_the_other() {
    let mut player = Player::new();
    let beside = |player: &mut Player, other| player.battle.beside(other, &player.state, &player.fight);
    // Neither the NPC nor who is out of the screen.
    assert_eq!((beside(&mut player, Other::First), beside(&mut player, Other::Next)), (Some(11), Some(11)));
    assert_eq!(beside(&mut player, Other::Previous), Some(12));
    let attack = |player: &mut Player, id| {
        let order = player.fight.order_of(GameCommand::Attack(id), &player.state).unwrap();
        player.fight.asked(&order);
    };
    attack(&mut player, 11);
    assert_eq!((beside(&mut player, Other::First), beside(&mut player, Other::Next)), (None, Some(12)));
    assert_eq!(beside(&mut player, Other::Previous), Some(12));
    attack(&mut player, 12);
    assert_eq!((beside(&mut player, Other::Next), beside(&mut player, Other::Previous)), (Some(11), Some(11)));
    // The list decides who is there and in which order.
    player.choose("sort", "name".into());
    assert_eq!(beside(&mut player, Other::First), None);
    player.choose("hidden", Value::map([("knights", true.into())]));
    assert_eq!(beside(&mut player, Other::Next), Some(11));
    player.choose("hidden", Value::map([("knights", true.into()), ("monsters", true.into())]));
    for other in [Other::First, Other::Next, Other::Previous] {
        assert_eq!(beside(&mut player, other), None);
    }
}
