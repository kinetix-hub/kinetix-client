// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_assets::Houses;
use kinetix_protocol::HouseRequest;
use kinetix_protocol::{BestBid, HouseLimits, HouseListing, HouseNews, HouseOutcome, HousePlans, HouseState, Tenancy};

use super::*;
use crate::clock;

const PAGE: &str = "cyclopedia-choice.houses";

/// Its name, its size and its town. The number is the place from 1, and the last one is a guildhall.
fn world(houses: &[(&str, u8, &str)]) -> Houses {
    let house = |(place, (name, size, town)): (usize, &(&str, u8, &str))| {
        let number = place as u8 + 1;
        let words = [group(2, name.as_bytes()), group(6, &[8, 90, 16, 91, 24, 7]), group(9, town.as_bytes())].concat();
        let is_guildhall = u8::from(number as usize == houses.len());
        group(4, &[&[8, number][..], &words, &[32, 100, 40, 2, 56, *size, 64, is_guildhall]].concat())
    };
    Houses::read(&houses.iter().enumerate().flat_map(house).collect::<Vec<_>>()).unwrap()
}

fn listing(house: u32, state: HouseState) -> HouseListing {
    HouseListing { house, is_rentable: true, state }
}

fn auctioned(house: u32, best: Option<(u64, u32)>, limit: Option<u64>) -> HouseListing {
    let best = best.map(|(price, ends_at)| BestBid { by: "Ana".into(), ends_at, price });
    listing(house, HouseState::Auctioned { best, limit, refusal: 0 })
}

fn rented(house: u32, own: Option<(u8, u8)>, plans: HousePlans) -> HouseListing {
    listing(house, HouseState::Rented(Tenancy { owner: "Bob".into(), paid_until: 1_800_000_000, own }, plans))
}

fn asked(requests: impl IntoIterator<Item = HouseRequest>) -> Vec<Order> {
    requests.into_iter().map(Order::Houses).collect()
}

fn now() -> u32 {
    today() as u32
}

impl Client {
    fn with_houses() -> Self {
        let mut client = Self::new();
        client.game.houses =
            world(&[("Lane 10", 20, "Thais"), ("Lane 2", 30, "Thais"), ("Inn", 5, "Carlin"), ("Hall", 99, "Thais")]);
        client.game.state.apply(&Message::Resource { kind: 0, amount: 5000 }, &|_| false).unwrap();
        client.stage.change("cyclopedia-choice.tab", "houses".into());
        client.stage.open_window(WINDOW);
        let orders = client.step();
        assert!(orders.contains(&Order::Houses(HouseRequest::Show(String::new()))), "{orders:?}");
        client
    }

    fn news(&mut self, news: HouseNews) -> Vec<Order> {
        self.cyclopedia.hear(&Message::Houses(Box::new(news)));
        self.step()
    }

    fn pick(&mut self, name: &str, value: impl Into<Value>) -> Vec<Order> {
        self.stage.change(&format!("{PAGE}.{name}"), value.into());
        self.step()
    }

    fn seen(&self) -> Vec<String> {
        self.texts("cyclopedia.houses.rows", "name")
    }

    fn about(&self, name: &str) -> String {
        self.stage.text(&format!("cyclopedia.houses.{name}"))
    }
}

#[test]
fn the_houses_are_filtered_and_put_in_order() {
    let mut client = Client::with_houses();
    assert!(client.seen().is_empty());
    assert_eq!(client.pick("town", "Thais"), asked([HouseRequest::Show("Thais".into())]));
    assert_eq!(client.seen(), ["Lane 2", "Lane 10"], "by the numbers and not by the letters");
    assert_eq!(client.texts("cyclopedia.houses.rows", "status"), ["updating", "updating"]);
    client.pick("sort", "size");
    assert_eq!(client.seen(), ["Lane 10", "Lane 2"]);

    let end = now() + 90_000;
    client.news(HouseNews::Listed(vec![auctioned(2, None, None), auctioned(1, Some((1_500_000, end)), None)]));
    client.pick("sort", "bid");
    assert_eq!(client.seen(), ["Lane 10", "Lane 2"]);
    assert_eq!(client.stage.text("cyclopedia.houses.rows.0.best.bid"), "1,500 k");
    assert!(client.stage.text("cyclopedia.houses.rows.0.best.ends").starts_with("1d "));
    assert_eq!(client.texts("cyclopedia.houses.rows", "status"), ["auctioned", "auctioned (no bid yet)"]);
    client.pick("state", "rented");
    assert!(client.seen().is_empty());
    client.pick("state", "all");
    client.pick("kind", "guildhalls");
    assert_eq!(client.seen(), ["Hall"]);

    client.stage.close(WINDOW);
    client.step();
    client.stage.change("cyclopedia-choice.tab", "houses".into());
    client.stage.open_window(WINDOW);
    let orders = client.step();
    assert!(orders.contains(&Order::Houses(HouseRequest::Show("Thais".into()))), "it is as it was left");
    assert_eq!(client.seen(), ["Hall"]);
}

#[test]
fn a_bid_is_checked_agreed_to_and_told() {
    let mut client = Client::with_houses();
    client.pick("town", "Thais");
    client.news(HouseNews::Listed(vec![auctioned(2, Some((800, now() + 500)), Some(900))]));
    assert_eq!(client.about("about.kind"), "auction");
    client.pick("form", "bid");
    assert_eq!(client.stage.number("cyclopedia-choice.houses.limit"), Some(900.0));
    for (limit, wrong, can) in [(5901, "poor", false), (800, "low", true), (801, "", true), (5900, "", true)] {
        client.pick("limit", limit);
        assert_eq!(
            (client.about("form.wrong-limit").as_str(), client.stage.is_true("cyclopedia.houses.form.can")),
            (wrong, can)
        );
    }
    assert!(client.pick("acts", true).is_empty());
    assert!(client.stage.interface.is_open("house-question"));
    client.stage.close("house-question");
    client.step();
    assert!(client.pick("agreed", true).is_empty(), "it was given up");
    client.pick("acts", true);
    assert_eq!(client.pick("agreed", true), asked([HouseRequest::Bid { house: 2, limit: 5900 }]));
    assert!(!client.stage.interface.is_open("house-question"));
    assert_eq!(client.about("form.deed"), "");

    client.news(HouseNews::Limits(HouseLimits { has: [1, 2, 0], most: [1, 3, 1], ..HouseLimits::default() }));
    client.news(HouseNews::Done(HouseOutcome { house: 2, action: 1, refusal: 13, is_outbid: false }));
    assert!(client.stage.interface.is_open("house-answer"));
    let answer = client.stage.text("house-answer.text");
    assert!(answer.contains("already have 1 house on") && answer.ends_with("is 1 house."), "{answer}");
    client.news(HouseNews::Done(HouseOutcome { house: 2, action: 1, refusal: 0, is_outbid: true }));
    assert!(client.stage.text("house-answer.text").contains("not the highest"));
    // An action and a reason that nobody knows.
    client.news(HouseNews::Done(HouseOutcome { house: 2, action: 99, refusal: 200, is_outbid: false }));
    client.news(HouseNews::Done(HouseOutcome { house: 2, action: 3, refusal: 200, is_outbid: false }));
    assert!(client.stage.text("house-answer.text").ends_with("Internal error"));
}

#[test]
fn an_own_house_is_left_or_given() {
    let mut client = Client::with_houses();
    client.news(HouseNews::Listed(vec![rented(3, Some((0, 4)), HousePlans::Stay)]));
    assert_eq!(client.seen(), ["Inn"]);
    assert_eq!(client.stage.text("cyclopedia.houses.about.deeds.0.why"), "");
    assert!(client.stage.text("cyclopedia.houses.about.deeds.1.why").starts_with("There is no character"));
    client.pick("form", "transfer");
    assert!(client.stage.is_true("cyclopedia.houses.form.wrong-to"));
    client.pick("to", " Eva ");
    client.pick("price", 70_u32);
    assert!(client.stage.is_true("cyclopedia.houses.form.can"), "the day is tomorrow at first");
    client.pick("year", clock::berlin_day(now()).0 + 1);
    client.pick("month", 2_u32);
    client.pick("day", 31_u32);
    assert_eq!(client.about("form.wrong-date"), "far");
    assert_eq!(client.stage.number("cyclopedia-choice.houses.day"), Some(1.0), "no month that short has it");
    assert!(client.pick("acts", true).is_empty());
    assert!(!client.stage.interface.is_open("house-question"));

    let plans = HousePlans::Transfer {
        date: 1_800_000_000,
        to: "Me".into(),
        price: 9,
        is_accepted: false,
        offered: Some((0, 0)),
        refusal: None,
    };
    client.news(HouseNews::Listed(vec![rented(1, None, plans)]));
    assert_eq!(client.seen(), ["Lane 10"], "the other one is no longer its own");
    client.pick("form", "accept");
    client.pick("acts", true);
    assert!(client.stage.text("house-question.text").contains("offered by Bob"));
    assert_eq!(client.pick("agreed", true), asked([HouseRequest::Accept(1)]));
    client.news(HouseNews::Listed(Vec::new()));
    assert!(client.seen().is_empty());
    assert_eq!(client.stage.value("cyclopedia.houses.seen"), Value::Nil);
}

#[test]
fn a_house_is_opened_from_the_map_and_shown_on_it() {
    let mut client = Client::with_houses();
    client.stage.change("cyclopedia-choice.house", 4_u32.into());
    assert_eq!(client.step(), asked([HouseRequest::Show("Thais".into())]));
    assert_eq!(client.seen(), ["Hall"]);
    client.pick("kind", "houses");
    client.pick("steps", 1_u32);
    assert_eq!(client.stage.number("cyclopedia.houses.seen"), Some(1.0), "the one after it");
    client.pick("steps", 9_u32);
    assert_eq!(client.stage.number("cyclopedia.houses.seen"), Some(1.0), "there is no other");
    client.click("#cyclopedia .house-to-map");
    assert_eq!(client.stage.text("cyclopedia-choice.tab"), "map");
    assert_eq!(client.stage.number("cyclopedia-choice.shown-house"), Some(1.0));
}

#[test]
fn the_arrows_go_through_the_list_only_while_the_pointer_is_over_it() {
    let mut client = Client::with_houses();
    client.pick("town", "Thais");
    assert!(!Cyclopedia::key(KeyCode::ArrowDown, &mut client.stage));
    client.stage.click("#cyclopedia .house-list houses-row").unwrap();
    client.step();
    assert!(!Cyclopedia::key(KeyCode::ArrowLeft, &mut client.stage));
    assert_eq!(client.stage.number("cyclopedia.houses.seen"), Some(2.0));
    assert!(Cyclopedia::key(KeyCode::ArrowDown, &mut client.stage));
    client.step();
    assert_eq!(client.stage.number("cyclopedia.houses.seen"), Some(1.0));
}
