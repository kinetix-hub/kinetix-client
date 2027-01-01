// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Cyclopedia and the creatures at the side, with the real files and without a window.

use std::rc::Rc;

use kinetix_assets::{Appearances, Races};
use kinetix_protocol::{
    BeastClass, BeastKills, BeastLine, BeastLoot, BeastNews, BeastPage, BeastRank, BeastReach, BeastStrength, Charm,
    CharmBook, CharmTarget, FollowedBeast,
};

use super::*;
use crate::arguments::Arguments;

mod bosses;
mod character;
mod difficulty;
mod houses;
mod items;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const TRACKER: &str = "bestiary-tracker";

struct Client {
    stage: Stage,
    game: Game,
    cyclopedia: Cyclopedia,
    layouts: Layouts,
}

fn group(name: u8, inside: &[u8]) -> Vec<u8> {
    [&[name << 3 | 2, inside.len() as u8], inside].concat()
}

/// The names as in the files of the game, and the numbers from 1.
fn races(names: &[&str]) -> Races {
    let race = |(place, name): (usize, &&str)| {
        group(1, &[&[8, place as u8 + 1][..], &group(2, name.as_bytes()), &group(3, &[8, 21])].concat())
    };
    Races::read(&names.iter().enumerate().flat_map(race).collect::<Vec<_>>()).unwrap()
}

fn line(race: u16, stage: u8) -> BeastLine {
    let rank = (stage > 0).then_some(BeastRank { difficulty: 3, rarity: 3 });
    BeastLine { race, warden: false, stage, rank, mastery: 0 }
}

fn class(name: &str, creatures: u16) -> BeastClass {
    BeastClass { name: name.into(), creatures, known: 1 }
}

fn page(race: u16, stage: u8) -> BeastPage {
    BeastPage {
        class: "Vermin".into(),
        line: line(race, stage),
        masteries: 0,
        kills: BeastKills { done: 150, steps: [50, 250, 1000] },
        loot: Vec::new(),
        strength: None,
        elements: Vec::new(),
        places: Vec::new(),
    }
}

fn followed(race: u16, done: u32, last: u16) -> FollowedBeast {
    FollowedBeast { race, kills: BeastKills { done, steps: [5, 10, last] }, is_done: done >= last.into() }
}

fn beasts(requests: impl IntoIterator<Item = BeastRequest>) -> Vec<Order> {
    requests.into_iter().map(Order::Beasts).collect()
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE, TRACKER] {
            stage.change(path, Value::Nil);
        }
        let mut game = Game::new(Rc::new(Appearances::read(&[]).unwrap()));
        game.races = races(&["rat", "cave rat", "spider"]);
        let mut client = Self { stage, game, cyclopedia: Cyclopedia::default(), layouts: Layouts::default() };
        client.cyclopedia.open(&client.layouts);
        client.step();
        client
    }

    fn opened() -> Self {
        let mut client = Self::new();
        client.stage.open_window(WINDOW);
        assert_eq!(client.step(), beasts([BeastRequest::Open]));
        client.hear(BeastNews::Classes(vec![class("Vermin", 3), class("Nobody", 0), class("bird", 9)]));
        client
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let orders = self.cyclopedia.update(Instant::now(), &self.game, &mut self.stage, &self.layouts);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn click(&mut self, selector: &str) -> Vec<Order> {
        self.stage.click(selector).unwrap_or_else(|| panic!("nothing matches '{selector}'"));
        self.step()
    }

    fn hear(&mut self, news: BeastNews) -> Vec<Order> {
        self.cyclopedia.hear(&Message::Beasts(Box::new(news)));
        self.step()
    }

    fn list(&mut self, class: &str, beasts: Vec<BeastLine>) {
        self.hear(BeastNews::List { class: class.into(), beasts, masteries: 12 });
    }

    fn place(&self) -> String {
        self.stage.text("cyclopedia.bestiary.place")
    }

    fn texts(&self, rows: &str, part: &str) -> Vec<String> {
        let Value::List(rows) = self.stage.value(rows) else { return Vec::new() };
        let text = |row: &Value| match row.get(part) {
            Some(Value::Text(text)) => text.clone(),
            _ => "-".into(),
        };
        rows.iter().map(text).collect()
    }
}

#[test]
fn the_bestiary_goes_from_the_classes_to_a_creature_and_back() {
    let mut client = Client::opened();
    assert_eq!(client.texts("cyclopedia.bestiary.classes", "name"), ["bird", "Vermin"]);
    assert!(!client.stage.is_true("cyclopedia.bestiary.can-back"));

    client.stage.change("cyclopedia-choice.class", "Vermin".into());
    assert_eq!(client.step(), beasts([BeastRequest::Class("Vermin".into())]));
    assert_eq!(client.place(), "classes", "until the server answers");
    client.list("Bird", vec![line(1, 1)]);
    assert_eq!(client.place(), "classes", "an answer to something else");
    client.stage.change("cyclopedia-choice.class", "Vermin".into());
    client.step();
    client.list("Vermin", vec![line(1, 4), line(2, 0), line(3, 2)]);
    assert_eq!(client.place(), "creatures");
    assert_eq!(client.texts("cyclopedia.bestiary.creatures", "name"), ["Rat", "-", "Spider"]);
    assert!(client.stage.is_true("cyclopedia.bestiary.creatures.1.look.is-shadow"));
    assert!(client.stage.is_true("cyclopedia.bestiary.creatures.0.is-done"));
    assert_eq!(client.stage.number("cyclopedia.bestiary.creatures.2.step"), Some(1.0));

    client.stage.change("cyclopedia-choice.show", 3_u32.into());
    assert_eq!(client.step(), beasts([BeastRequest::Show(3)]));
    client.hear(BeastNews::Page(Box::new(page(3, 2))));
    assert_eq!(client.place(), "creature");
    assert_eq!(client.stage.text("cyclopedia.bestiary.creature.name"), "Spider");
    client.click("#cyclopedia #back");
    assert_eq!(client.place(), "creatures");
    client.click("#cyclopedia #back");
    assert_eq!(client.place(), "classes");
}

#[test]
fn a_list_has_pages_of_fifteen() {
    let mut client = Client::opened();
    client.hear(BeastNews::Classes((0..31).map(|place| class(&format!("{place:02}"), 1)).collect()));
    let shown = |client: &Client| client.texts("cyclopedia.bestiary.classes", "name").len();
    assert_eq!((shown(&client), client.stage.number("cyclopedia.bestiary.pages")), (15, Some(3.0)));
    for (way, page, count) in [(1, 2.0, 15), (1, 3.0, 1), (1, 3.0, 1), (-1, 2.0, 15)] {
        client.stage.change("cyclopedia-choice.turn", f64::from(way).into());
        client.step();
        assert_eq!((client.stage.number("cyclopedia.bestiary.page"), shown(&client)), (Some(page), count));
    }
    client.hear(BeastNews::Classes(vec![class("One", 1)]));
    assert_eq!(client.stage.number("cyclopedia.bestiary.page"), Some(1.0), "the page that was seen is gone");
}

#[test]
fn creatures_are_found_by_a_part_of_their_names() {
    let mut client = Client::opened();
    let search = |client: &mut Client, text: &str| {
        client.stage.change("cyclopedia-choice.search", text.into());
        client.stage.change("cyclopedia-choice.find", true.into());
        client.step()
    };
    assert_eq!(search(&mut client, "  "), []);
    assert_eq!(client.place(), "classes");
    assert_eq!(search(&mut client, " RAT "), beasts([BeastRequest::Races(vec![1, 2])]));
    assert_eq!(client.stage.text("cyclopedia-choice.search"), "");
    client.list("", vec![line(1, 1)]);
    assert_eq!(client.texts("cyclopedia.bestiary.creatures", "name"), ["Rat"]);
    assert_eq!(search(&mut client, "nothing like it"), []);
    assert_eq!(client.place(), "creatures");
    assert!(client.texts("cyclopedia.bestiary.creatures", "name").is_empty());
}

#[test]
fn the_page_of_a_creature_shows_what_is_known() {
    let mut client = Client::opened();
    client.cyclopedia.bestiary.look_at(1);
    client.hear(BeastNews::Page(Box::new(page(1, 2))));
    let at = |client: &Client, path: &str| client.stage.value(&format!("cyclopedia.bestiary.creature.{path}"));
    let filled = [0, 1, 2].map(|part| at(&client, &format!("kills.parts.{part}.filled")));
    assert_eq!(filled, [100.0, 50.0, 0.0].map(Value::Number));
    assert_eq!((at(&client, "strength"), at(&client, "elements.0.kind")), (Value::Nil, Value::Nil));

    let loot = |item, rarity, event| BeastLoot { item, name: "cheese".into(), many: true, rarity, event };
    let strength = BeastStrength {
        charm_points: 15,
        attacks: BeastReach::Afar,
        casts: true,
        health: 20,
        experience: 5,
        speed: 67,
        armor: 1,
        mitigation: 0.05,
    };
    client.hear(BeastNews::Page(Box::new(BeastPage {
        line: BeastLine { warden: true, mastery: 21, ..line(1, 4) },
        masteries: 12,
        loot: vec![loot(3607, 0, false), loot(0, 4, true)],
        strength: Some(strength),
        elements: vec![(0, 100), (1, 0), (2, -10), (3, 110), (4, 80)],
        places: vec!["Rookgaard".into(), String::new(), "Thais".into()],
        ..page(1, 4)
    })));
    assert_eq!(at(&client, "strength.attacks"), "afar".into());
    assert_eq!(
        (at(&client, "strength.mitigation.whole"), at(&client, "strength.mitigation.cents")),
        (Value::Number(0.0), "05".into())
    );
    assert_eq!((at(&client, "mastery.bonus"), at(&client, "warden-points")), (Value::Number(2.1), 10_u32.into()));
    assert_eq!(at(&client, "places"), "Rookgaard\nThais".into());
    let kinds = client.texts("cyclopedia.bestiary.creature.elements", "kind");
    assert_eq!(kinds, ["neutral", "immune", "heals", "weak", "strong", "-", "-", "-"]);
    assert_eq!(client.texts("cyclopedia.bestiary.creature.loot", "rarity"), ["common", "very-rare"]);
    assert_eq!(
        (at(&client, "loot.0.slots.0.name"), at(&client, "loot.1.slots.0.thing")),
        ("cheese".into(), Value::Nil)
    );
    assert!(matches!(at(&client, "loot.0.slots"), Value::List(slots) if slots.len() == 15));
}

#[test]
fn what_is_learned_is_asked_again_where_the_player_is() {
    let mut client = Client::opened();
    assert_eq!(client.hear(BeastNews::Learned(1)), beasts([BeastRequest::Open]));
    client.cyclopedia.bestiary.look_at(1);
    client.hear(BeastNews::Page(Box::new(page(1, 1))));
    assert_eq!(client.hear(BeastNews::Learned(1)), beasts([BeastRequest::Show(1)]));
    client.stage.close(WINDOW);
    client.step();
    assert_eq!(client.hear(BeastNews::Learned(1)), []);
    assert_eq!(client.stage.value(DATA), Value::Nil);
}

#[test]
fn a_creature_is_followed_from_its_page_up_to_fifty() {
    let mut client = Client::opened();
    client.cyclopedia.bestiary.look_at(1);
    client.hear(BeastNews::Page(Box::new(page(1, 1))));
    assert_eq!(client.click("#cyclopedia .follow"), beasts([BeastRequest::Follow { race: 1, on: true }]));
    assert!(!client.stage.is_true("cyclopedia.follows"), "only after the server agrees");
    client.hear(BeastNews::Followed { bosses: false, all: vec![followed(1, 1, 50)] });
    assert!(client.stage.is_true("cyclopedia.follows"));
    assert_eq!(client.click("#cyclopedia .follow"), beasts([BeastRequest::Follow { race: 1, on: false }]));
    client.hear(BeastNews::Followed { bosses: false, all: (100..150).map(|race| followed(race, 1, 50)).collect() });
    assert!(client.stage.is_true("cyclopedia.is-full"));
    client.stage.change("cyclopedia-choice.follow", 1_u32.into());
    assert_eq!(client.step(), []);
}

#[test]
fn the_creatures_at_the_side_are_sorted_and_open_their_pages() {
    let mut client = Client::new();
    client.stage.open_window(TRACKER);
    let all = vec![followed(1, 40, 50), followed(2, 900, 1000), followed(3, 0, 25)];
    client.hear(BeastNews::Followed { bosses: false, all });
    client.hear(BeastNews::Followed { bosses: true, all: Vec::new() });
    let names = |client: &Client| client.texts("bestiary-tracker.rows", "name");
    assert_eq!(names(&client), ["Rat", "Spider", "Cave Rat"]);
    client.stage.change("layout.bestiary-tracker.order", "name".into());
    client.step();
    assert_eq!(names(&client), ["Cave Rat", "Rat", "Spider"]);
    client.stage.change("layout.bestiary-tracker.order", "percent".into());
    client.stage.change("layout.bestiary-tracker.backwards", true.into());
    client.step();
    assert_eq!(names(&client), ["Cave Rat", "Rat", "Spider"]);

    client.stage.change("cyclopedia-choice.leave", 3_u32.into());
    assert_eq!(client.step(), beasts([BeastRequest::Follow { race: 3, on: false }]));
    client.stage.change("cyclopedia-choice.leave", 9_u32.into());
    assert_eq!(client.step(), []);
    assert_eq!(client.click("#bestiary-tracker .beast"), beasts([BeastRequest::Open, BeastRequest::Show(2)]));
    client.hear(BeastNews::Page(Box::new(page(2, 1))));
    assert_eq!(client.place(), "creature");

    client.cyclopedia.close(&mut client.stage);
    client.step();
    assert_eq!(client.stage.value(TRACKER), Value::Nil);
}

fn charm(number: u8, tier: u8, used: Option<(u16, u32)>) -> Charm {
    Charm { number, tier, used }
}

/// Enflame and Bless are free, Dodge is turned against the cave rat, and Wound is locked.
fn book() -> CharmBook {
    let target = |race, only_minor, charmed| CharmTarget { race, only_minor, charmed };
    CharmBook {
        reset_price: 5_000,
        charms: vec![charm(0, 0, None), charm(1, 1, None), charm(8, 3, Some((2, 800))), charm(12, 2, None)],
        free: Some(4),
        targets: vec![target(1, false, None), target(2, false, Some(true)), target(3, true, None)],
    }
}

impl Client {
    fn with_charms(gold: u64, points: u64) -> Self {
        let mut client = Self::opened();
        for (kind, amount) in [(1, gold), (0x1E, points), (0x1F, 500)] {
            client.game.state.apply(&Message::Resource { kind, amount }, &|_| false).unwrap();
        }
        client.stage.change("cyclopedia-choice.tab", "charms".into());
        client.hear(BeastNews::Charms(book()));
        client
    }

    fn charms(&self, path: &str) -> Value {
        self.stage.value(&format!("cyclopedia.charms.{path}"))
    }

    fn set(&mut self, path: &str, value: impl Into<Value>) -> Vec<Order> {
        self.stage.change(&format!("cyclopedia-choice.{path}"), value.into());
        self.step()
    }

    /// Nothing is asked of the server before the player agrees.
    fn agree(&mut self, button: &str) -> Vec<Order> {
        assert_eq!(self.click(button), [], "{button}");
        assert!(self.stage.interface.is_open(QUESTION), "{button}");
        let orders = self.click("#charm-question #yes");
        assert!(!self.stage.interface.is_open(QUESTION));
        orders
    }
}

#[test]
fn the_charms_are_shown_and_one_is_always_chosen() {
    let mut client = Client::with_charms(1_000, 300);
    let names = |client: &Client| client.texts("cyclopedia.charms.cards", "name");
    assert_eq!(names(&client), ["Dodge", "Enflame", "Wound"]);
    assert_eq!(client.charms("chosen.name"), "Dodge".into());
    assert_eq!(client.charms("chosen.why-not-improve"), "charms.why.complete".into());
    assert_eq!(client.texts("cyclopedia.charms.chosen.creatures", "name"), ["Cave Rat"]);
    assert_eq!(client.charms("why-not-reset"), "charms.why.no-gold-to-reset".into());

    client.set("charm", 1_u32);
    assert_eq!((client.charms("chosen.cost"), client.charms("chosen.is-short")), (600_u32.into(), true.into()));
    assert_eq!(client.charms("chosen.next-percent"), Value::Number(10.0));
    assert_eq!(client.texts("cyclopedia.charms.chosen.creatures", "name"), ["Rat"], "the others cannot have it");

    client.set("charm-kind", "minor");
    assert_eq!(names(&client), ["Bless"]);
    assert_eq!(client.texts("cyclopedia.charms.chosen.creatures", "name"), ["Cave Rat", "Rat", "Spider"]);
    client.set("charm-search", "RAT");
    assert_eq!(client.texts("cyclopedia.charms.chosen.creatures", "name"), ["Cave Rat", "Rat"]);
    client.set("charm-kind", "major");
    assert_eq!(client.charms("chosen.name"), "Enflame".into(), "each kind keeps its own");
    assert_eq!(client.stage.text("cyclopedia-choice.charm-search"), "");
}

#[test]
fn a_change_of_a_charm_is_asked_first() {
    let mut client = Client::with_charms(6_000, 900);
    assert_eq!(client.agree("#charm-clear"), beasts([BeastRequest::RemoveCharm(8)]));
    assert_eq!(client.agree("#charm-reset"), beasts([BeastRequest::ResetCharms]));
    client.set("charm", 1_u32);
    assert_eq!(client.agree("#charm-improve"), beasts([BeastRequest::ImproveCharm(1)]));
    assert_eq!(client.charms("chosen.why-not-assign"), "charms.why.no-creature".into());
    client.click("#cyclopedia .charm-name");
    assert!(client.stage.is_true("cyclopedia.charms.cards.1.is-picked"));
    assert_eq!(client.agree("#charm-assign"), beasts([BeastRequest::AssignCharm { charm: 1, race: 1 }]));

    client.click("#charm-improve");
    client.click("#charm-question #no");
    assert_eq!(client.set("charm-agreed", true), [], "it was refused");
    client.hear(BeastNews::Charms(CharmBook { free: Some(0), targets: Vec::new(), ..book() }));
    assert_eq!(client.charms("chosen.why-not-assign"), "charms.why.none-left".into());
    client.hear(BeastNews::Charms(CharmBook { free: None, charms: Vec::new(), ..book() }));
    assert_eq!((client.charms("chosen"), client.charms("has-limit")), (Value::Nil, false.into()));
    assert_eq!(client.charms("why-not-reset"), "charms.why.no-charms".into());
}

#[test]
fn a_creature_gets_and_loses_charms_in_its_page() {
    let mut client = Client::with_charms(1_000, 0);
    client.cyclopedia.bestiary.look_at(1);
    client.hear(BeastNews::Page(Box::new(page(1, 4))));
    client.set("tab", "bestiary");
    assert!(!client.stage.is_true("cyclopedia.slots.can-do"));
    client.click("#cyclopedia .charm-slot.of-minor");
    assert_eq!(client.stage.text("cyclopedia-choice.slot-charm"), "Bless");
    assert_eq!(client.agree("#charm-slot-do"), beasts([BeastRequest::AssignCharm { charm: 12, race: 1 }]));
    let charms = vec![charm(12, 2, Some((1, 800))), charm(1, 1, None)];
    client.hear(BeastNews::Charms(CharmBook { charms, ..book() }));
    assert_eq!(client.stage.text("cyclopedia.slots.minor.name"), "Bless");
    assert!(client.stage.is_true("cyclopedia.slots.clears"));
    assert_eq!(client.agree("#charm-slot-do"), beasts([BeastRequest::RemoveCharm(12)]));
    client.click("#cyclopedia .charm-slot.of-minor");
    assert_eq!(client.stage.value("cyclopedia.slots.chosen"), Value::Nil, "a second click lets go of it");

    let slot = client.stage.interface.area("#cyclopedia .charm-slot.of-minor").unwrap();
    client.stage.interface.pointer_moved(slot.x + 20.0, slot.y + 20.0);
    client.stage.interface.pointer_pressed_right();
    client.stage.interface.pointer_released_right();
    client.step();
    client.step();
    assert_eq!(client.stage.text("cyclopedia-choice.tab"), "charms");
    assert_eq!(client.charms("chosen.name"), "Bless".into());

    client.set("tab", "bestiary");
    client.hear(BeastNews::Page(Box::new(page(1, 3))));
    client.click("#cyclopedia .charm-slot.of-major");
    assert!(!client.stage.is_true("cyclopedia.slots.can-do"), "not all is known of it");
}
