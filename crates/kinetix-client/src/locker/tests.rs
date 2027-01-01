// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::Stored;
use kinetix_script::Command;

use super::*;
use crate::arguments::Arguments;
use crate::wares::tests::{files, market};

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Visit {
    stage: Stage,
    state: State,
    files: Appearances,
    locker: Locker,
}

impl Visit {
    /// A sword that may have a tier, a gem that is in the locker and one that is not.
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let sword = market(20, &[0x82, 3, 2, 8, 2]);
        let files = files(&[(1, "sword", &sword), (2, "gem", &market(15, &[])), (3, "ruby", &market(15, &[]))]);
        Self { stage, state: State::default(), files, locker: Locker::default() }
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let mut orders = Vec::new();
        for request in std::mem::take(&mut self.stage.requests) {
            if let Command::Game(command) = request {
                orders.extend(self.locker.order_of(command, &self.files, &self.stage));
            }
        }
        orders.extend(self.locker.update_search(&self.state, &self.files, &mut self.stage));
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn hear(&mut self, message: Message) {
        self.locker.hear(&message);
        assert_eq!(self.step(), []);
    }

    fn click(&mut self, selector: &str) -> Vec<Order> {
        self.stage.click(selector).unwrap_or_else(|| panic!("{selector} is not there"));
        self.step()
    }

    fn change(&mut self, name: &str, value: Value) {
        self.stage.change(&format!("{CHOICE}.{name}"), value);
        self.step();
        self.step();
    }

    fn seen(&self) -> Vec<String> {
        let key = |place: usize| self.stage.text(&format!("locker.things.{place}.key"));
        (0..9).map(key).filter(|key| !key.is_empty()).collect()
    }
}

fn stored() -> Message {
    let of = |id, tier, amount| Stored { id, tier, amount };
    Message::Stored(vec![of(1, 3, 1), of(2, 0, 40)])
}

#[test]
fn things_are_listed_by_kind_or_by_name() {
    let mut visit = Visit::new();
    assert_eq!(visit.step(), []);
    assert!(!visit.stage.interface.is_open(WINDOW));
    visit.hear(stored());
    assert!(visit.stage.interface.is_open(WINDOW) && visit.seen().is_empty());
    visit.change("kind", "swords".into());
    assert_eq!(visit.seen(), ["1:0", "1:3"]);
    visit.change("only-stored", true.into());
    assert_eq!(visit.seen(), ["1:3"]);
    visit.change("only-stored", false.into());
    visit.change("tier", "2".into());
    assert_eq!(visit.seen(), ["1:2"], "there may be none of it");
    visit.change("tier", "all".into());
    visit.change("one-handed", true.into());
    assert_eq!(visit.seen(), ["1:0", "1:3"]);
    // A search is in every kind, and a kind ends the search.
    visit.change("search", "r".into());
    visit.change("one-handed", false.into());
    assert_eq!(
        (visit.seen(), visit.stage.text("locker-choice.kind")),
        (vec!["3:0".into(), "1:0".into(), "1:3".into()], String::new())
    );
    visit.change("kind", "valuables".into());
    assert_eq!(
        (visit.seen(), visit.stage.text("locker-choice.search")),
        (vec!["2:0".into(), "3:0".into()], String::new())
    );
    assert!(!visit.stage.is_true("locker.has-arms"));
}

#[test]
fn a_search_shows_where_things_are_and_takes_them() {
    let mut visit = Visit::new();
    visit.hear(stored());
    visit.change("kind", "swords".into());
    visit.change("chosen", "1:3".into());
    assert_eq!(visit.click("#depot-search .show"), [Order::Search { id: 1, tier: Some(3) }]);
    visit.change("chosen", "2:0".into());
    assert_eq!(visit.click("#depot-search .show"), [Order::Search { id: 2, tier: None }]);

    let gem = Item { id: 2, amount: 30, ..Item::default() };
    visit.hear(Message::Found(Box::new(Found { id: 2, inbox: (30, vec![gem]), stash: 10, ..Found::default() })));
    assert_eq!(visit.stage.text("locker-choice.place"), "stash", "the first that has it");
    assert_eq!((visit.locker.in_stash(2), visit.locker.in_stash(1)), (10, 0));
    assert!(visit.stage.interface.area("#depot-search .take").is_none());
    visit.click("#depot-search .in-inbox");
    assert_eq!(visit.stage.text("locker.items.0.amount"), "30");
    assert_eq!(place_of("locker.items.4", &visit.stage), Some((true, 4)));
    assert_eq!(visit.click("#depot-search .take"), [Order::TakeFound { id: 2, tier: None, in_inbox: true }]);
    // It is not there any more.
    visit.hear(Message::Found(Box::new(Found { id: 2, stash: 10, ..Found::default() })));
    assert_eq!(visit.stage.text("locker-choice.place"), "stash");

    assert_eq!(visit.click("#depot-search .up"), [Order::OpenSearch]);
    visit.hear(stored());
    assert!(visit.stage.interface.area("#depot-search .list").is_some());
    assert_eq!(visit.click("#depot-search .close"), [Order::CloseSearch]);
    assert_eq!(visit.step(), []);
    visit.hear(stored());
    visit.hear(Message::SearchClosed);
    assert!(!visit.stage.interface.is_open(WINDOW));
}
