// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_core::Position;
use kinetix_protocol::Skin;

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    podiums: Podiums,
}

fn skin(race: u16, name: &str, look: u16) -> Skin {
    let item = if look == 0 { 39003 } else { 0 };
    Skin { race, own: Some((name.into(), Outfit { look, item, ..Outfit::default() })) }
}

fn podium() -> CreaturePodium {
    CreaturePodium {
        outfit: Outfit::default(),
        race: 0,
        skins: vec![
            skin(9, "Orshabaal", 201),
            skin(7, "Bibby", 21),
            skin(8, "The Head", 0),
            Skin { race: 4, own: None },
        ],
        at: Position { x: 100, y: 200, z: 7 },
        id: 38707,
        stack: 1,
        shows_podium: true,
        shows_creature: true,
        direction: Direction::West,
    }
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let mut new = Self { stage, podiums: Podiums::default() };
        new.hear();
        new
    }

    fn hear(&mut self) {
        self.podiums.hear(&Message::CreaturePodium(Box::new(podium())));
        assert_eq!(self.step(), None);
        assert!(self.stage.interface.is_open(WINDOW));
    }

    fn step(&mut self) -> Option<Order> {
        self.stage.update();
        let order = self.podiums.update(&Races::default(), &mut self.stage);
        self.stage.update();
        self.stage.paint(|_| {});
        order
    }

    fn click(&mut self, selector: &str) -> Option<Order> {
        self.stage.click(selector).unwrap();
        self.step()
    }

    fn names(&self) -> Vec<String> {
        let Value::List(cards) = self.stage.value("podium.cards") else { return Vec::new() };
        cards.iter().map(|card| card.get("name").unwrap().to_string()).collect()
    }
}

#[test]
fn a_creature_is_chosen_turned_and_put_on_the_podium() {
    let mut ana = Client::new();
    // The one that the files do not know is not there.
    assert_eq!(ana.names(), ["Bibby", "Orshabaal", "The Head"]);
    assert!(!ana.stage.is_true("podium.cards.0.is-chosen"));
    ana.click("look-card");
    assert!(ana.stage.is_true("podium.cards.0.is-chosen"));
    ana.click(".turn.to-right");
    ana.click(".turn.to-right");
    ana.click(".turn.to-left");
    let order = ana.click("#ok");
    let chosen = WardrobeRequest::ShowCreature {
        race: 7,
        at: podium().at,
        id: 38707,
        stack: 1,
        direction: Direction::South,
        shows_podium: true,
        shows_creature: true,
    };
    assert_eq!(order, Some(Order::Wardrobe(chosen)));
    assert!(!ana.stage.interface.is_open(WINDOW) && ana.stage.value(CHOICE) == Value::Nil);
}

#[test]
fn a_search_shows_only_what_has_it() {
    let mut ana = Client::new();
    ana.stage.change("podium-choice.search", "HA".into());
    ana.step();
    assert_eq!(ana.names(), ["Orshabaal"]);
    ana.hear();
    assert_eq!((ana.names().len(), ana.stage.text("podium-choice.search")), (3, String::new()));
}

#[test]
fn something_has_to_be_seen() {
    let mut ana = Client::new();
    ana.stage.change("podium-choice.podium", Value::Bool(false));
    ana.stage.change("podium-choice.floor", Value::Bool(false));
    ana.step();
    assert!(!ana.stage.is_true("podium.can-confirm"), "nobody was chosen");
    assert_eq!(ana.click("#ok"), None);
    ana.stage.change("podium-choice.pick", Value::Number(8.0));
    ana.step();
    assert!(!ana.stage.is_true("podium.can-confirm"), "it only looks like a thing");
    ana.stage.change("podium-choice.pick", Value::Number(9.0));
    ana.step();
    assert!(ana.stage.is_true("podium.can-confirm"));
    ana.stage.change("podium-choice.creature", Value::Bool(false));
    ana.step();
    assert!(!ana.stage.is_true("podium.can-confirm"));
    ana.click("#cancel");
    assert!(!ana.stage.interface.is_open(WINDOW));
    // The floor stays as the player left it.
    ana.hear();
    assert!(!ana.stage.is_true("podium-choice.floor") && ana.stage.is_true("podium-choice.podium"));
}
