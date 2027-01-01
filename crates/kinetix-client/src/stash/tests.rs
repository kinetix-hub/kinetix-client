// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::MarketPrice;
use kinetix_script::{Command, GameCommand};

use super::*;
use crate::arguments::Arguments;
use crate::wares::tests::{files, market};

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Visit {
    stage: Stage,
    files: Appearances,
    prices: Prices,
    layouts: Layouts,
    stash: Stash,
}

impl Visit {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let gem = market(15, &[0xC2, 2, 6, 10, 2, b'A', b'l', 32, 9]);
        let mut prices = Prices::default();
        prices.learn(&[MarketPrice { item: 2, tier: None, price: 70 }]);
        let mut new = Self {
            stage,
            files: files(&[(1, "Blue gem", &gem), (2, "apple", &market(6, &[])), (3, "cheese", &market(6, &[]))]),
            prices,
            layouts: Layouts::default(),
            stash: Stash::default(),
        };
        new.stash.open(&mut new.stage, &new.layouts);
        new
    }

    fn step(&mut self) -> Vec<Command> {
        self.stage.update();
        let asked = std::mem::take(&mut self.stage.requests);
        self.stash.update(&self.files, &self.prices, &mut self.stage, &self.layouts);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        asked
    }

    fn seen(&mut self) -> Vec<String> {
        self.step();
        let name = |place: usize| self.stage.text(&format!("stash.things.{place}.number"));
        (0..5).map(name).filter(|name| !name.is_empty()).collect()
    }
}

#[test]
fn the_stash_is_sorted_and_searched() {
    let mut visit = Visit::new();
    visit.step();
    assert!(!visit.stage.interface.is_open(WINDOW));
    visit.stash.hear(&[(1, 30_000), (2, 4), (3, 500), (4, 0)]);
    assert_eq!(visit.seen(), ["2", "1", "3"], "by name, and nothing that is not there");
    assert!(visit.stage.interface.is_open(WINDOW));
    assert_eq!(visit.stage.text("stash.things.1.thing.count"), "30k");
    for (order, ids) in [
        ("name-backwards", ["3", "1", "2"]),
        ("market", ["2", "1", "3"]),
        ("npc", ["1", "2", "3"]),
        ("total-npc-backwards", ["2", "3", "1"]),
        ("amount", ["1", "3", "2"]),
        ("amount-backwards", ["2", "3", "1"]),
    ] {
        visit.stage.change("layout.stash.order", order.into());
        assert_eq!(visit.seen(), ids, "{order}");
    }
    visit.stage.change(SEARCH, " GEM".into());
    assert_eq!(visit.seen(), ["1"]);
    visit.stage.change(SEARCH, "".into());
    visit.stage.change("layout.stash.kind", "food".into());
    assert_eq!(visit.seen(), ["2", "3"]);
    visit.stage.change("layout.stash.kind", "all".into());
    visit.stage.change("layout.stash.buyer", "Al".into());
    assert_eq!(visit.seen(), ["1"]);
}

#[test]
fn a_click_takes_something_out_and_the_window_closes_alone() {
    let mut visit = Visit::new();
    visit.stash.hear(&[(1, 30_000)]);
    visit.step();
    visit.stage.click("#stash item-slot").unwrap();
    assert_eq!(visit.step(), [Command::Game(GameCommand::TakeOut { id: 1, asks: false })]);
    visit.stash.hear(&[(1, 20_000)]);
    visit.step();
    assert_eq!((visit.stash.amount(1), visit.stash.amount(2)), (20_000, 0));
    visit.stage.click("#stash #close").unwrap();
    visit.step();
    visit.step();
    assert!(!visit.stage.interface.is_open(WINDOW));
    assert_eq!(visit.stage.value(DATA), Value::Nil);
}
