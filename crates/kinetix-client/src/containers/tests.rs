// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::{Inside, Message};
use kinetix_script::Command;

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Player {
    stage: Stage,
    state: State,
    files: Appearances,
    layouts: Layouts,
    containers: Containers,
}

fn bag(window: u8, capacity: u8, things: u8) -> Container {
    let item = Item { id: 2, ..Item::default() };
    Container {
        window,
        item: item.clone(),
        name: format!("bag {window}"),
        capacity,
        can_change: true,
        total: things.into(),
        items: vec![item; things.into()],
        ..Container::default()
    }
}

impl Player {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        stage.change(DATA, Value::Nil);
        let mut new = Self {
            stage,
            state: State::default(),
            files: Appearances::read(&[]).unwrap(),
            layouts: Layouts::default(),
            containers: Containers::default(),
        };
        new.containers.open(&mut new.stage, &new.layouts);
        new
    }

    fn hear(&mut self, message: Message) -> Vec<Order> {
        self.state.apply(&message, &|_| false).unwrap();
        self.step()
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let orders = self.containers.update(&self.state, &self.files, &mut self.stage, &self.layouts);
        self.stage.update();
        orders
    }

    fn show(&mut self, container: Container) {
        assert_eq!(self.hear(Message::Container(Box::new(container))), []);
    }

    /// What the scripts asked of the game after a press.
    fn click(&mut self, part: &str) -> Vec<Order> {
        self.stage.click(part).unwrap_or_else(|| panic!("{part}"));
        self.asked()
    }

    /// Presses one of the first entries of the menu, that are all as high.
    fn choose(&mut self, entry: u8) -> Vec<Order> {
        let first = self.stage.interface.area("#context-menu .entry").unwrap();
        let interface = &mut self.stage.interface;
        interface.pointer_moved(first.x + 20.0, first.y + first.height * (f32::from(entry) + 0.5));
        interface.pointer_pressed();
        interface.pointer_released();
        self.asked()
    }

    fn asked(&mut self) -> Vec<Order> {
        self.stage.update();
        let asked = std::mem::take(&mut self.stage.requests);
        let game =
            asked.into_iter().filter_map(|asked| if let Command::Game(game) = asked { Some(game) } else { None });
        game.filter_map(|game| order_of(game, &self.state)).collect()
    }

    fn height(&self, window: u8) -> f32 {
        self.stage.interface.window_area(&copy_of(WINDOW, window)).unwrap().height
    }
}

#[test]
fn each_container_has_its_own_window() {
    let mut player = Player::new();
    player.show(bag(0, 8, 3));
    player.show(bag(3, 20, 9));
    assert!(player.stage.interface.is_open("container#0") && player.stage.interface.is_open("container#3"));
    let texts: Vec<_> = player.stage.interface.texts().map(ToString::to_string).collect();
    assert!(texts.contains(&"Bag 0".to_owned()) && texts.contains(&"Bag 3".to_owned()), "{texts:?}");

    player.hear(Message::ContainerClosed(0));
    assert!(!player.stage.interface.is_open("container#0") && player.stage.interface.is_open("container#3"));
    assert_eq!(player.stage.text("containers.0"), "");
}

#[test]
fn a_window_is_as_high_as_what_is_inside() {
    let mut player = Player::new();
    player.show(bag(0, 20, 5));
    assert_eq!(player.height(0), 103.0, "two lines of slots, the title and the borders");
    // It stays so when more comes.
    let item = Item { id: 2, ..Item::default() };
    for _ in 0..5 {
        player.hear(Message::Inside { window: 0, change: Inside::Added(0, item.clone()) });
    }
    assert_eq!(player.height(0), 103.0);
    player.show(Container { has_pages: true, ..bag(1, 20, 1) });
    assert_eq!(player.height(1), 90.0, "one line and the pages");
}

#[test]
fn closing_the_window_tells_the_server_once() {
    let mut player = Player::new();
    player.show(bag(2, 8, 1));
    player.click("#container .close");
    assert_eq!(player.step(), [Order::CloseContainer(2)]);
    assert_eq!(player.step(), []);
    player.hear(Message::ContainerClosed(2));
    // The same number is used again by the next one.
    player.show(bag(2, 8, 1));
    assert!(player.stage.interface.is_open("container#2"));
}

#[test]
fn the_buttons_ask_the_server() {
    let mut player = Player::new();
    let many = Container { has_parent: true, has_pages: true, total: 45, first: 20, ..bag(1, 20, 20) };
    player.show(many.clone());
    assert_eq!(player.stage.text("containers.1.page"), "2");
    assert_eq!(player.stage.text("containers.1.pages"), "3");
    assert_eq!(player.click("#container .up"), [Order::OpenParent(1)]);
    assert_eq!(player.click("#container .before"), [Order::TurnPage { window: 1, first: 0, filter: 0 }]);
    assert_eq!(player.click("#container .after"), [Order::TurnPage { window: 1, first: 40, filter: 0 }]);
    player.show(Container { first: 40, ..many });
    assert!(player.stage.interface.area("#container .after").is_none(), "there is no page after the last one");
}

#[test]
fn a_page_that_does_not_exist_is_not_asked_for() {
    let mut player = Player::new();
    player.show(Container { has_pages: true, total: 21, ..bag(1, 20, 20) });
    let page = |page| order_of(GameCommand::TurnPage { window: 1, page }, &player.state);
    assert_eq!([page(0), page(3)], [None, None]);
    assert!(page(2).is_some());
    assert_eq!(order_of(GameCommand::TurnPage { window: 9, page: 1 }, &player.state), None);
}

#[test]
fn choosing_an_order_turns_the_manual_one_off() {
    let mut player = Player::new();
    player.show(Container { can_sort: true, ..bag(0, 8, 2) });
    assert_eq!(player.stage.text("containers.0.is-manual"), "false");
    player.stage.change("layout.containers.manual", Value::Bool(true));
    player.step();
    assert_eq!(player.stage.text("containers.0.is-manual"), "true");
    player.click("#container .menu");
    player.step();
    let orders = player.choose(2);
    assert_eq!(orders, [Order::Sort { window: 0, by: 2, containers_first: false, nested: false }]);
    player.step();
    assert_eq!(player.stage.text("containers.0.is-manual"), "false");
}

#[test]
fn what_is_done_in_nested_containers_is_asked_first() {
    let mut player = Player::new();
    player.show(Container { can_sort: true, ..bag(0, 8, 2) });
    player.stage.change("layout.containers.nested", Value::Bool(true));
    player.step();
    player.click("#container .menu");
    player.step();
    assert_eq!(player.choose(0), []);
    player.step();
    assert!(player.stage.interface.is_open("container-question"));
    let orders = player.click("#container-question #yes");
    assert_eq!(orders, [Order::Sort { window: 0, by: 0, containers_first: false, nested: true }]);
}

/// Heights that the official client kept for its own: 47, 84 and 158 for one, two and four lines, without the title.
#[test]
fn the_heights_are_those_of_the_official_client() {
    for (things, inside) in [(1, 47.0), (5, 84.0), (16, 158.0)] {
        let mut player = Player::new();
        player.show(bag(0, 20, things));
        assert_eq!(player.height(0), inside + 19.0, "{things}");
    }
}

#[test]
fn a_place_of_the_data_is_a_place_of_the_container() {
    assert_eq!(place_of("containers.3.items.12"), Some((3, Some(12))));
    assert_eq!(place_of("containers.3.any"), Some((3, None)));
    for path in ["containers", "containers.3", "containers.3.thing", "containers.3.items.x", "containers.300.any"] {
        assert_eq!(place_of(path), None, "{path}");
    }
}
