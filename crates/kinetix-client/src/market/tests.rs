// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only
use kinetix_protocol::Stored;
use kinetix_script::Command;

use super::*;
use crate::arguments::Arguments;
use crate::wares::tests::{files, market};

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const SWORD: OfferPage = OfferPage::Of { id: 1, tier: 3 };

struct Visit {
    stage: Stage,
    state: State,
    files: Appearances,
    market: Market,
}

impl Visit {
    /// A sword that may have a tier and a gem. The character has one and 40 of them.
    fn new(money: u64) -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let sword = market(20, &[0x82, 3, 2, 8, 2]);
        let files = files(&[(1, "sword", &sword), (2, "gem", &market(15, &[]))]);
        let mut state = State::default();
        state.apply(&Message::Resource { kind: 0, amount: money }, &|_| false).unwrap();
        let mut visit = Self { stage, state, files, market: Market::default() };
        assert_eq!(visit.step(), []);
        assert_eq!(visit.hear(entered(0)), []);
        visit
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let mut orders = Vec::new();
        for request in std::mem::take(&mut self.stage.requests) {
            if let Command::Game(command) = request {
                orders.extend(self.market.order_of(command, &self.stage));
            }
        }
        orders.extend(self.market.update(&self.state, &self.files, &mut self.stage));
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn hear(&mut self, message: Message) -> Vec<Order> {
        self.market.hear(&message);
        self.step()
    }

    fn click(&mut self, selector: &str) -> Vec<Order> {
        let selector = format!("#market {selector}");
        self.stage.click(&selector).unwrap_or_else(|| panic!("{selector} is not there"));
        let mut orders = self.step();
        orders.extend(self.step());
        orders
    }

    fn change(&mut self, name: &str, value: impl Into<Value>) -> Vec<Order> {
        self.stage.change(&format!("{CHOICE}.{name}"), value.into());
        let mut orders = self.step();
        orders.extend(self.step());
        orders
    }

    fn text(&self, name: &str) -> String {
        self.stage.text(&format!("{DATA}.{name}"))
    }
}

fn entered(own: u8) -> Message {
    let of = |id, tier, amount| Stored { id, tier, amount };
    Message::Market { own, goods: vec![of(1, 3, 1), of(2, 0, 40)] }
}

fn offer(number: u16, price: u64, amount: u16, by: &str) -> Offer {
    Offer { id: OfferId { time: 90, number }, item: 2, price, amount, by: by.into(), ..Offer::default() }
}

#[test]
fn a_thing_that_is_chosen_is_asked_for_once() {
    let mut visit = Visit::new(1_000);
    assert!(visit.stage.interface.is_open(WINDOW));
    visit.change("kind", "swords");
    assert_eq!(visit.change("chosen", "1:3"), [Order::SeeOffers(SWORD, true)]);
    assert_eq!(visit.step(), []);
    assert_eq!(visit.change("chosen", "2:0"), [Order::SeeOffers(OfferPage::Of { id: 2, tier: 0 }, false)]);
    assert_eq!(visit.hear(entered(1)), [], "what it has changed");
}

#[test]
fn what_a_menu_asked_for_is_chosen_when_the_window_opens() {
    let mut visit = Visit::new(1_000);
    visit.stage.close(WINDOW);
    assert_eq!(visit.step(), [Order::LeaveMarket]);
    visit.market.hear(&entered(0));
    let asked = visit.hear(Message::Offers { page: SWORD, buys: Vec::new(), sells: Vec::new() });
    assert_eq!(asked, [Order::SeeOffers(SWORD, true)]);
    assert_eq!(visit.stage.text("market-choice.chosen"), "1:3");
}

#[test]
fn an_offer_is_accepted_as_far_as_the_money_and_the_things_go() {
    let mut visit = Visit::new(1_000);
    visit.change("chosen", "2:0");
    let sells = vec![offer(1, 300, 9, "Ana"), offer(2, 200, 2, "Bea"), offer(3, 5_000, 1, "Cid")];
    let buys = vec![offer(4, 10, 90, "Ana"), offer(5, 20, 3, "Bea")];
    visit.hear(Message::Offers { page: OfferPage::Of { id: 2, tier: 0 }, buys, sells });
    let names = ["sell.offers.0.by", "sell.offers.2.by", "buy.offers.0.by", "sell.offers.2.is-possible"];
    assert_eq!(names.map(|name| visit.text(name)), ["Bea", "Cid", "Bea", "false"], "the best one is the first");
    assert!(visit.click(".accept-sell").is_empty(), "nothing is chosen");

    visit.change("sell", "90:1");
    assert_eq!([visit.text("sell.amount"), visit.text("sell.most"), visit.text("sell.total")], ["1", "3", "300"]);
    visit.change("sell-amount", 9_u32);
    assert_eq!(visit.click(".accept-sell"), [Order::AcceptOffer(OfferId { time: 90, number: 1 }, 3)]);
    visit.change("buy", "90:4");
    assert_eq!(visit.text("buy.most"), "40");
    assert_eq!(visit.click(".accept-buy"), [Order::AcceptOffer(OfferId { time: 90, number: 4 }, 1)]);
    visit.change("sell", "90:3");
    assert!(visit.click(".accept-sell").is_empty(), "it costs too much");
}

#[test]
fn an_offer_is_made_with_its_fee() {
    let mut visit = Visit::new(1_000);
    visit.change("chosen", "2:0");
    assert!(visit.click(".make").is_empty(), "it has no price");
    visit.change("price", "1000");
    visit.change("amount", 5_u32);
    let sums = ["making.worth", "making.fee", "making.total", "making.most"];
    assert_eq!(sums.map(|name| visit.text(name)), ["5000", "125", "4875", "40"]);
    visit.change("anonymous", true);
    let order = |sells, amount, price| Order::MakeOffer { sells, id: 2, tier: None, amount, price, is_anonymous: true };
    assert_eq!(visit.click(".make"), [order(true, 5, 1_000)]);

    // The other side begins again.
    visit.change("side", "buy");
    assert_eq!(visit.stage.text("market-choice.price"), "");
    visit.change("price", "100");
    visit.change("amount", 99_u32);
    assert_eq!(sums.map(|name| visit.text(name)), ["900", "23", "923", "9"]);
    assert_eq!(visit.click(".make"), [order(false, 9, 100)]);
    visit.hear(entered(MOST_OWN));
    assert!(visit.click(".make").is_empty(), "it has as many offers as it may");
}

#[test]
fn details_are_written_in_lines() {
    let mut visit = Visit::new(0);
    visit.change("chosen", "2:0");
    let mut texts = vec![String::new(); MARKET_TEXTS];
    (texts[1], texts[14]) = ("7".into(), "1.00 oz".into());
    let day = |deals, total, highest, lowest| MarketDay { deals, total, highest, lowest };
    let sold = vec![day(2, 3_000, 2_000, 1_000), day(1, 600, 600, 600)];
    visit.hear(Message::MarketDetails(Box::new(MarketDetails { id: 2, tier: 0, texts, bought: vec![], sold })));
    assert!(visit.change("page", "details").is_empty());
    assert_eq!(visit.text("about"), "Attack: 7\nWeight: 1.00 oz");
    let sold =
        "Number of Transactions: 3\n  Highest Price: 2,000 gold\n  Average Price: 1,200 gold\n  Lowest Price: 600";
    assert!(visit.text("days").contains(sold), "{}", visit.text("days"));
    visit.change("chosen", "1:3");
    assert_eq!(visit.text("about"), "", "of something else");
}

#[test]
fn own_offers_are_taken_back_and_the_last_button_goes_back_and_out() {
    let mut visit = Visit::new(0);
    assert_eq!(visit.change("page", "own"), [Order::SeeOffers(OfferPage::Own, false)]);
    let sells = vec![Offer { item: 1, tier: 3, ..offer(7, 10, 1, "") }];
    visit.hear(Message::Offers { page: OfferPage::Own, buys: vec![], sells: sells.clone() });
    assert_eq!(visit.text("sell.offers.0.name"), "sword (Tier 3)");
    visit.change("sell", "90:7");
    assert_eq!(visit.click(".cancel-sell"), [Order::CancelOffer(OfferId { time: 90, number: 7 })]);

    assert_eq!(visit.change("page", "history"), [Order::SeeOffers(OfferPage::History, false)]);
    assert_eq!(visit.text("sell.number"), "0", "the others are gone");
    let buys = vec![Offer { end: OfferEnd::Accepted, ..offer(8, 10, 1, "") }];
    visit.hear(Message::Offers { page: OfferPage::History, buys, sells });
    assert_eq!(["buy.offers.0.end", "sell.offers.0.end"].map(|name| visit.text(name)), ["bought", "active"]);

    assert!(visit.click(".back").is_empty());
    assert_eq!(visit.stage.text("market-choice.page"), "offers");
    assert_eq!(visit.click(".back"), [Order::LeaveMarket]);
    visit.hear(entered(0));
    visit.hear(Message::MarketClosed);
    assert!(!visit.stage.interface.is_open(WINDOW));
}

#[test]
fn a_price_is_typed_and_an_amount_grows_step_by_step() {
    let mut visit = Visit::new(90_000);
    visit.change("chosen", "2:0");
    visit.click(".price");
    for digit in ["5", "0", "0"] {
        assert!(visit.stage.interface.write(digit));
        visit.step();
    }
    assert_eq!(visit.stage.text("market-choice.price"), "500");
    for _ in 0..3 {
        visit.click(".making .more");
    }
    assert_eq!(visit.text("making.amount"), "4");
}
