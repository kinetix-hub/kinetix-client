// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_script::Command;

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Trading {
    stage: Stage,
    files: Appearances,
    barter: Barter,
}

impl Trading {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        Self { stage, files: Appearances::read(&[]).unwrap(), barter: Barter::default() }
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let mut orders = Vec::new();
        for request in std::mem::take(&mut self.stage.requests) {
            if let Command::Game(command) = request {
                orders.extend(self.barter.order_of(command));
            }
        }
        orders.extend(self.barter.update(&self.files, &mut self.stage));
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn offer(&mut self, is_theirs: bool, name: &str, ids: &[u16]) {
        let items = ids.iter().map(|id| Item { id: *id, ..Item::default() }).collect();
        self.barter.hear(&Message::TradeOffer { is_theirs, name: name.into(), items });
        assert_eq!(self.step(), []);
    }

    fn click(&mut self, selector: &str) -> Vec<Order> {
        self.stage.click(selector).unwrap_or_else(|| panic!("{selector} is not there"));
        self.step()
    }

    fn is_open(&self) -> bool {
        self.stage.interface.is_open(WINDOW)
    }
}

#[test]
fn both_offer_and_the_player_accepts_once() {
    let mut ana = Trading::new();
    assert_eq!(ana.step(), []);
    ana.offer(false, "Ana", &[5]);
    assert!(ana.is_open() && ana.stage.interface.area("#player-trade .accept").is_none());
    ana.offer(true, "Bia", &[7, 8, 9]);
    assert_eq!(ana.click("#player-trade .theirs > item-slot"), [Order::LookInTrade { is_theirs: true, place: 0 }]);
    assert_eq!(ana.click("#player-trade .own > item-slot"), [Order::LookInTrade { is_theirs: false, place: 0 }]);
    assert_eq!(ana.click("#player-trade .accept"), [Order::AcceptTrade]);
    assert_eq!(ana.stage.text("player-trade.state"), "agreed");
    assert!(ana.stage.interface.area("#player-trade .accept").is_none());
    assert_eq!(ana.barter.order_of(GameCommand::AcceptTrade), None);
    ana.barter.hear(&Message::TradeClosed);
    assert_eq!(ana.step(), []);
    assert!(!ana.is_open() && ana.stage.value(DATA) == Value::Nil);
}

#[test]
fn a_trade_is_given_up_by_its_button_or_by_closing_the_window() {
    let mut ana = Trading::new();
    ana.offer(false, "Ana", &[5]);
    assert_eq!(ana.click("#player-trade .reject"), [Order::RejectTrade]);
    assert!(ana.is_open(), "the server says when it is over");
    ana.stage.close(WINDOW);
    assert_eq!(ana.step(), [Order::RejectTrade]);
    assert_eq!((ana.step(), ana.stage.value(DATA)), (vec![], Value::Nil));
    // What comes late from the server opens nothing.
    ana.barter.hear(&Message::TradeClosed);
    assert_eq!(ana.step(), []);
    assert!(!ana.is_open());
    // The next trade is another one.
    ana.offer(true, "Bia", &[7]);
    assert!(ana.is_open() && ana.stage.value("player-trade.own") == Value::Nil);
}
