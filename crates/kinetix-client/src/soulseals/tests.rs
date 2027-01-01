// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::rc::Rc;

use kinetix_assets::Appearances;

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    game: Game,
    soulseals: Soulseals,
}

/// The name, the difficulty and the rarity of each creature, numbered from 1.
fn races(all: &[(&str, u8, u8)]) -> Races {
    let group = |name: u8, inside: &[u8]| [&[name << 3 | 2, inside.len() as u8], inside].concat();
    let race = |(place, (name, difficulty, rarity)): (usize, &(&str, u8, u8))| {
        let rest = [32, *difficulty, 40, *rarity];
        group(1, &[&[8, place as u8 + 1][..], &group(2, name.as_bytes()), &group(3, &[8, 21]), &rest].concat())
    };
    Races::read(&all.iter().enumerate().flat_map(race).collect::<Vec<_>>()).unwrap()
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let mut game = Game::new(Rc::new(Appearances::read(&[]).unwrap()));
        game.races = races(&[("rat", 1, 0), ("demon", 5, 0), ("bear", 1, 1), ("yeti", 2, 3), ("bat", 0, 0)]);
        let mut client = Self { stage, game, soulseals: Soulseals::default() };
        client.earn(25);
        client.hear(&[3]);
        client
    }

    fn earn(&mut self, amount: u64) {
        self.game.state.apply(&Message::Resource { kind: SOULSEALS, amount }, &|_| false).unwrap();
    }

    fn hear(&mut self, mastered: &[u16]) {
        self.soulseals.hear(&Message::Soulseals(mastered.to_vec()));
        assert_eq!(self.step(), None);
        assert!(self.stage.interface.is_open(WINDOW));
    }

    fn step(&mut self) -> Option<Order> {
        self.stage.update();
        let order = self.soulseals.update(&self.game, &mut self.stage);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        order
    }

    fn click(&mut self, selector: &str) -> Option<Order> {
        self.stage.click(selector).unwrap_or_else(|| panic!("nothing matches '{selector}'"));
        self.step()
    }

    fn names(&self) -> Vec<String> {
        let Value::List(rows) = self.stage.value("soulseals.rows") else { return Vec::new() };
        rows.iter().map(|row| row.get("name").unwrap().to_string()).collect()
    }
}

#[test]
fn the_common_creatures_are_there_and_the_mastered_ones_come_last() {
    let mut ana = Client::new();
    assert_eq!(ana.names(), ["Bat", "Demon", "Rat", "Bear"]);
    assert!(ana.stage.is_true("soulseals.rows.3.is-mastered"));
    assert_eq!(ana.stage.text("soulseals.rows.1.price"), "60");
    ana.hear(&[]);
    assert_eq!(ana.names(), ["Bat", "Bear", "Demon", "Rat"]);
}

#[test]
fn the_player_is_asked_before_the_soulseals_are_paid() {
    let mut ana = Client::new();
    assert!(!ana.stage.is_true("soulseals.can-fight"), "nobody was chosen");
    assert_eq!(ana.click("#fight"), None);
    assert!(!ana.stage.interface.is_open(QUESTION));
    ana.stage.point(".soulseals-names table-row");
    for _ in 0..3 {
        assert!(Soulseals::key(KeyCode::ArrowDown, &mut ana.stage));
    }
    ana.step();
    assert_eq!(ana.stage.text("soulseals.name"), "Bat");
    assert!(Soulseals::key(KeyCode::ArrowDown, &mut ana.stage));
    ana.step();
    assert!(ana.stage.text("soulseals.name") == "Demon" && !ana.stage.is_true("soulseals.can-fight"));
    ana.earn(60);
    ana.step();
    assert!(ana.stage.is_true("soulseals.can-fight"));
    assert_eq!(ana.click("#fight"), None);
    assert_eq!(ana.stage.text("soulseals-question.price"), "60");
    assert_eq!(ana.click("#soulseals-question #cancel"), None);
    assert!(ana.stage.interface.is_open(WINDOW) && !ana.stage.interface.is_open(QUESTION));
    ana.click("#fight");
    assert_eq!(ana.click("#soulseals-question #ok"), Some(Order::FightInSoulpit(2)));
    assert!(!ana.stage.interface.is_open(WINDOW) && !ana.stage.interface.is_open(QUESTION));
}

#[test]
fn another_search_or_difficulty_forgets_who_was_chosen() {
    let mut ana = Client::new();
    ana.click("table-row");
    assert_eq!(ana.stage.text("soulseals.name"), "Bat");
    ana.stage.change("soulseals-choice.difficulty", "trivial".into());
    ana.step();
    assert_eq!((ana.names(), ana.stage.text("soulseals.name")), (vec!["Rat".into(), "Bear".into()], String::new()));
    ana.stage.change("soulseals-choice.search", "EA".into());
    ana.step();
    assert_eq!(ana.names(), ["Bear"]);
    ana.click("#close");
    assert!(!ana.stage.interface.is_open(WINDOW));
    ana.hear(&[]);
    assert_eq!(ana.names().len(), 4, "it opens as if for the first time");
}
