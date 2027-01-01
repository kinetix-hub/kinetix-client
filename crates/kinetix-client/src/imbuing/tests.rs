// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The shrine and the window at the side with the real files and without a window.

use std::rc::Rc;
use std::time::Duration;

use kinetix_assets::Appearances;
use kinetix_protocol::{Imbued, Imbuement, Ingredient, Item, Lasting, OnShrine, Standing, WornImbuements};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    game: Game,
    hands: Hands,
    layouts: Layouts,
    imbuing: Imbuing,
    now: Instant,
}

fn imbuement(number: u32, strength: u8) -> Imbuement {
    Imbuement {
        number,
        name: format!("Imbuement {number}"),
        about: "Raises capacity by 15.".into(),
        strength,
        icon: 1,
        seconds: 72_000,
        ingredients: vec![Ingredient { id: 100, name: "fang".into(), amount: 20 }],
        price: 5_000,
    }
}

/// The offers are not in the order in which they are shown: 16 goes before 1, by what they do.
fn shrine(lies: OnShrine) -> Box<Shrine> {
    let offers = vec![imbuement(1, 0), imbuement(16, 0), imbuement(2, 1), imbuement(17, 1)];
    Box::new(Shrine { lies, has_blank_scroll: true, offers, owned: vec![(100, 20)] })
}

fn thing(places: Vec<Option<Imbued>>) -> Box<Shrine> {
    shrine(OnShrine::Thing { id: 3366, tier: 0, places })
}

fn used() -> Option<Imbued> {
    Some(Imbued { imbuement: imbuement(5, 1), left: 36_000, removal: 15_000 })
}

fn asks(request: ImbuingRequest) -> Vec<Order> {
    vec![Order::Imbuing(request)]
}

impl Client {
    fn new(gold: u64, has_premium: bool) -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE, tracker::DATA, question::WINDOW] {
            stage.change(path, Value::Nil);
        }
        let mut game = Game::new(Rc::new(Appearances::read(&[]).unwrap()));
        let standing = Message::Standing(Standing { has_premium, ..Standing::default() });
        for message in [Message::Resource { kind: 1, amount: gold }, standing] {
            game.state.apply(&message, &|_| false).unwrap();
        }
        let (hands, layouts) = (Hands::default(), Layouts::default());
        let mut client = Self { stage, game, hands, layouts, imbuing: Imbuing::default(), now: Instant::now() };
        client.imbuing.open(&client.layouts);
        assert_eq!(client.step(), []);
        client
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let orders = self.imbuing.update(self.now, &self.game, &mut self.hands, &mut self.stage, &self.layouts);
        self.stage.update();
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn hear(&mut self, message: &Message) -> Vec<Order> {
        self.imbuing.hear(message, self.now);
        self.step()
    }

    fn click(&mut self, selector: &str) -> Vec<Order> {
        self.stage.click(selector);
        self.step()
    }

    fn numbers(&self) -> Vec<f64> {
        let Value::List(offers) = self.stage.value("imbuing.offers") else { return Vec::new() };
        (0..offers.len()).filter_map(|place| self.stage.number(&format!("imbuing.offers.{place}.number"))).collect()
    }
}

#[test]
fn nothing_can_be_done_until_something_lies_on_the_shrine() {
    let mut client = Client::new(50_000, true);
    assert_eq!(client.hear(&Message::Shrine(shrine(OnShrine::Nothing))), []);
    assert!(client.stage.interface.is_open(WINDOW));
    assert_eq!((client.stage.text("imbuing.kind"), client.numbers()), ("nothing".into(), vec![]));
    assert!(!client.stage.is_true("imbuing.can-act"));
    assert_eq!(client.click(".imbuing-way:last"), asks(ImbuingRequest::Scrolls));
    // The window closes by the player, and the server knows of it once.
    assert_eq!(client.click("#close"), asks(ImbuingRequest::Close));
    assert_eq!(client.step(), []);
    client.hear(&Message::Shrine(shrine(OnShrine::Nothing)));
    assert_eq!(client.hear(&Message::ShrineClosed), []);
    assert!(!client.stage.interface.is_open(WINDOW));
}

#[test]
fn an_empty_place_is_imbued_after_it_is_confirmed() {
    let mut client = Client::new(5_000, true);
    client.hear(&Message::Shrine(thing(vec![None, None])));
    assert_eq!((client.numbers(), client.stage.text("imbuing.strength")), (vec![16.0, 1.0], "basic".into()));
    assert!(!client.stage.is_true("imbuing.has-chosen"));
    client.stage.change("imbuing-choice.strength", "intricate".into());
    client.step();
    assert_eq!((client.numbers(), client.stage.text("imbuing.strength")), (vec![17.0, 2.0], "intricate".into()));
    // The first of the three is the basic one.
    client.click(".imbuing-levels .imbuing-button");
    assert_eq!((client.numbers(), client.stage.text("imbuing.strength")), (vec![16.0, 1.0], "basic".into()));
    client.stage.change("imbuing-choice.place", 1.into());
    client.stage.change("imbuing-choice.number", 1.into());
    client.step();
    assert_eq!(client.stage.text("imbuing.acting"), "Imbue Empty Slot with \"Imbuement 1\"");
    assert_eq!(client.click(".imbuing-act"), []);
    assert!(client.stage.interface.is_open(question::WINDOW));
    assert_eq!(client.click("#yes"), asks(ImbuingRequest::Imbue { place: 1, number: 1 }));
    assert!(!client.stage.interface.is_open(question::WINDOW));
    assert_eq!(client.step(), []);

    // The server shows it again, with the place as it was, and says what came of it.
    client.imbuing.hear(&Message::Outcome { kind: 1, text: "No luck.".into(), value: 0 }, client.now);
    client.hear(&Message::Shrine(thing(vec![None, used()])));
    assert_eq!((client.numbers(), client.stage.text("imbuing.listing")), (vec![5.0], "imbued".into()));
    assert_eq!(client.stage.text("imbuing-question.text"), "No luck.");
    client.click("#ok");
    assert!(!client.stage.interface.is_open(question::WINDOW));
    // What lasts is half of it, and the gold does not reach to clear it.
    assert_eq!(client.stage.number("imbuing.lasts.percent"), Some(50.0));
    assert!(client.stage.is_true("imbuing.short") && !client.stage.is_true("imbuing.can-act"));
}

#[test]
fn what_is_missing_keeps_it_from_being_done() {
    for (gold, owned, can) in [(5_000, 20, true), (4_999, 20, false), (5_000, 19, false)] {
        let mut client = Client::new(gold, false);
        let mut shrine = thing(vec![None]);
        shrine.owned = vec![(100, owned)];
        client.hear(&Message::Shrine(shrine));
        client.stage.change("imbuing-choice.number", 1.into());
        client.step();
        assert_eq!(client.stage.is_true("imbuing.can-act"), can);
        client.stage.change("imbuing-choice.act", true.into());
        client.step();
        assert_eq!(client.stage.interface.is_open(question::WINDOW), can);
    }
}

#[test]
fn an_imbuement_is_cleared_for_gold() {
    let mut client = Client::new(15_000, false);
    client.hear(&Message::Shrine(thing(vec![used()])));
    client.click(".imbuing-act");
    assert_eq!(client.stage.text("imbuing-question.about"), "clear");
    // No is no, and the window stays.
    assert_eq!(client.click("#no"), []);
    client.click(".imbuing-act");
    assert_eq!(client.click("#yes"), asks(ImbuingRequest::Clear(0)));
}

#[test]
fn without_a_premium_account_only_the_basic_ones_are_chosen() {
    let mut client = Client::new(50_000, false);
    client.hear(&Message::Shrine(thing(vec![None])));
    client.stage.change("imbuing-choice.strength", "intricate".into());
    client.stage.change("imbuing-choice.scroll", true.into());
    assert_eq!(client.step(), []);
    assert_eq!(client.stage.text("imbuing.strength"), "basic");
    client.stage.change("store-choice", Value::Nil);
    client.click(".imbuing-way.for-premium");
    assert_eq!(client.stage.text("store-choice.open"), "premium");
}

#[test]
fn a_scroll_begins_with_the_first_of_the_intricate_ones() {
    let mut client = Client::new(50_000, true);
    client.hear(&Message::Shrine(shrine(OnShrine::Scroll { has_room: true })));
    assert_eq!((client.numbers(), client.stage.text("imbuing.strength")), (vec![17.0, 2.0], "intricate".into()));
    assert_eq!(client.stage.text("imbuing.acting"), "Imbue Blank Scroll with \"Imbuement 17\"");
    client.click(".imbuing-act");
    assert_eq!(client.click("#yes"), asks(ImbuingRequest::Imbue { place: 0, number: 17 }));
}

#[test]
fn the_window_is_away_while_the_player_points_at_a_thing() {
    let mut client = Client::new(50_000, true);
    client.hear(&Message::Shrine(shrine(OnShrine::Nothing)));
    assert_eq!(client.click(".imbuing-way"), []);
    assert!(client.hands.is_choosing(Asker::Imbuing) && !client.stage.interface.is_open(WINDOW));
    assert_eq!(client.step(), []);
    client.hands.stop_choosing(Asker::Imbuing);
    assert_eq!(client.step(), []);
    assert!(client.stage.interface.is_open(WINDOW));
    // The server may end it meanwhile.
    client.click(".imbuing-way");
    client.hear(&Message::ShrineClosed);
    assert!(!client.hands.is_choosing(Asker::Imbuing) && !client.stage.interface.is_open(WINDOW));
}

#[test]
fn what_the_pointer_is_over_is_explained() {
    let mut client = Client::new(50_000, true);
    client.hear(&Message::Shrine(thing(vec![None])));
    client.stage.change("imbuing-choice.number", 1.into());
    client.step();
    client.stage.point("#imbuing .ingredient-0");
    client.step();
    assert_eq!(client.stage.text("imbuing.words"), "This imbuement needs fang.");
    client.stage.point("#close");
    client.step();
    assert_eq!(client.stage.text("imbuing.words"), "");
}

#[test]
fn the_tracker_is_followed_while_it_is_open() {
    let mut client = Client::new(0, true);
    let lasting = |left, runs| Some(Lasting { name: "Strike".into(), icon: 1, left, runs });
    let row = |slot, places| WornImbuements { slot, item: Item { id: 100, ..Item::default() }, places };
    client.stage.open_window(tracker::WINDOW);
    assert_eq!(client.step(), asks(ImbuingRequest::Follow(true)));
    client.hear(&Message::WornImbuements(vec![
        row(1, vec![lasting(7_200, true), None]),
        row(4, vec![lasting(600, true)]),
        row(5, vec![]),
        row(6, vec![lasting(20_000, false)]),
    ]));
    let slots = |client: &Client| {
        (0..4)
            .filter_map(|place| client.stage.number(&format!("imbuement-tracker.rows.{place}.slot")))
            .collect::<Vec<_>>()
    };
    // What takes none is never shown.
    assert_eq!(slots(&client), [1.0, 4.0, 6.0]);
    let text = |client: &Client, path: &str| client.stage.text(&format!("imbuement-tracker.rows.{path}"));
    assert_eq!((text(&client, "0.places.0.left"), text(&client, "0.places.0.state")), ("2h00".into(), "used".into()));
    assert_eq!(tracker::place_of("imbuement-tracker.rows.1.item", &client.stage), Some(4));
    assert_eq!(tracker::place_of("imbuement-tracker.rows.1", &client.stage), None);

    // The time goes on by itself, but not for what does not run.
    assert!(client.imbuing.wake_at().is_some_and(|at| at <= client.now + Duration::from_secs(1)));
    client.now += Duration::from_secs(300);
    client.step();
    assert_eq!((text(&client, "1.places.0.left"), text(&client, "2.places.0.left")), ("5m00".into(), "5h33".into()));
    // Filters by the time that is left.
    for kind in ["used", "empty", "lasting"] {
        client.stage.change(&format!("{}.{kind}", tracker::LAYOUT), false.into());
    }
    client.step();
    assert_eq!(slots(&client), [4.0]);
    client.stage.close(tracker::WINDOW);
    assert_eq!(client.step(), asks(ImbuingRequest::Follow(false)));
    assert_eq!(client.imbuing.wake_at(), None);
}

#[test]
fn what_was_just_imbued_can_be_cleared_at_once() {
    let mut client = Client::new(50_000, true);
    client.hear(&Message::Shrine(thing(vec![None])));
    client.stage.change("imbuing-choice.number", 1.into());
    client.step();
    client.click(".imbuing-act");
    client.stage.interface.key(kinetix_ui::Key::Enter, false);
    assert_eq!(client.step(), asks(ImbuingRequest::Imbue { place: 0, number: 1 }));
    client.hear(&Message::Shrine(thing(vec![used()])));
    client.step();
    client.click(".imbuing-act");
    assert!(client.stage.interface.is_open(question::WINDOW));
}
