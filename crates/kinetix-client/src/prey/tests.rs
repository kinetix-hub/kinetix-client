// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The preys with the real files and without a window.

use std::rc::Rc;
use std::time::Duration;

use kinetix_assets::Appearances;
use kinetix_protocol::{Outfit, Prey, Quarry, Standing};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Client {
    stage: Stage,
    game: Game,
    preys: Preys,
    now: Instant,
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

fn quarry(name: &str) -> Quarry {
    Quarry { name: name.into(), outfit: Outfit { look: 34, ..Outfit::default() } }
}

const BONUS: PreyBonus = PreyBonus { kind: 2, percent: 25, stars: 7 };

fn active(left: u16) -> PreyState {
    PreyState::Active { quarry: quarry("Dragon"), bonus: BONUS, left }
}

fn nine(bonus: Option<PreyBonus>) -> PreyState {
    let names = ["Rat", "Bear", "Wolf", "Hero", "Orc", "Ghoul", "Troll", "Demon", "Hydra"];
    PreyState::Choosing { bonus, from: names.map(quarry).into() }
}

fn any(races: &[u16]) -> PreyState {
    PreyState::ChoosingAny { bonus: Some(BONUS), races: races.into() }
}

fn asks(slot: u8, request: PreyRequest) -> Vec<Order> {
    vec![Order::Prey { slot, request }]
}

impl Client {
    fn new() -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE, tracker::DATA, question::WINDOW] {
            stage.change(path, Value::Nil);
        }
        let mut game = Game::new(Rc::new(Appearances::read(&[]).unwrap()));
        game.races = races(&["rat", "Cave Rat", "spider", "Bear"]);
        Self { stage, game, preys: Preys::default(), now: Instant::now() }
    }

    /// With gold for two lists, and the wildcards.
    fn opened(cards: u64, states: [PreyState; 3]) -> Self {
        let mut client = Self::new();
        client.preys.is_allowed = true;
        for (kind, amount) in [(0, 2_000), (1, 1_000), (WILDCARDS, cards)] {
            client.game.state.apply(&Message::Resource { kind, amount }, &|_| false).unwrap();
        }
        client.hear(PreyNews::Prices { list: 1_500, bonus: 1, any: 5 });
        for (slot, state) in (0..).zip(states) {
            client.tell(slot, state, 7_200, PreyRenewal::None);
        }
        client.stage.open_window(WINDOW);
        assert_eq!(client.step(), []);
        client
    }

    fn tell(&mut self, slot: u8, state: PreyState, free_in: u32, renewal: PreyRenewal) {
        self.hear(PreyNews::Slot(Prey { slot, state, free_in, renewal }));
    }

    fn hear(&mut self, news: PreyNews) {
        self.preys.hear(&Message::Prey(Box::new(news)), self.now);
        assert_eq!(self.step(), []);
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let orders = self.preys.update(self.now, &self.game, &mut self.stage);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn click(&mut self, selector: &str) -> Vec<Order> {
        self.stage.click(selector).unwrap_or_else(|| panic!("nothing matches '{selector}'"));
        self.step()
    }

    /// What is asked, if anything.
    fn asked(&self) -> String {
        if self.stage.interface.is_open(question::WINDOW) {
            self.stage.text("prey-question.about")
        } else {
            String::new()
        }
    }

    fn texts(&self, rows: &str, part: &str) -> Vec<String> {
        let Value::List(rows) = self.stage.value(rows) else { return Vec::new() };
        let text = |row: &Value| match row.get(part) {
            Some(Value::Text(text)) => text.clone(),
            _ => "-".into(),
        };
        rows.iter().map(text).collect()
    }

    fn explained(&mut self, selector: &str) -> Vec<String> {
        self.stage.point(selector).unwrap_or_else(|| panic!("nothing matches '{selector}'"));
        assert_eq!(self.step(), []);
        self.texts("prey.words", "text")
    }
}

#[test]
fn each_state_has_its_own_form() {
    let client = Client::opened(9, [active(5_000), nine(None), PreyState::Locked { only_store: true }]);
    let text = |path: &str| client.stage.text(&format!("prey.{path}"));
    assert_eq!([text("first.view"), text("second.view"), text("third.view")], ["current", "list", "locked"]);
    assert_eq!([text("first.caption"), text("first.time"), text("first.bonus")], ["Dragon", "01:23", "improved-xp"]);
    assert_eq!([text("second.caption"), text("third.caption")], ["Select your prey creature", "Locked"]);
    assert_eq!([text("first.look-of"), text("second.look-of")], ["change", "reactivate"]);
    assert_eq!(client.stage.number("prey.money.gold"), Some(3_000.0));
    assert!(client.stage.interface.area("#prey .third .prey-by-store").is_some());
    assert!(client.stage.interface.area("#prey .third .prey-by-premium").is_none());
}

#[test]
fn a_creature_of_the_list_is_marked_and_then_confirmed() {
    let mut client = Client::opened(9, [nine(None), nine(None), PreyState::Inactive]);
    assert_eq!(client.click("#prey .second .prey-confirm"), []);
    client.stage.change("prey-choice.picked", (EACH + 4).into());
    assert_eq!(client.step(), []);
    assert_eq!(client.stage.text("prey.second.caption"), "Selected: Orc");
    // The same list again keeps the mark, and another one does not.
    client.tell(1, nine(None), 10, PreyRenewal::None);
    assert!(client.stage.is_true("prey.second.is-picked"));
    assert_eq!(client.click("#prey .second .prey-confirm"), asks(1, PreyRequest::Choose(4)));
    client.tell(1, nine(Some(BONUS)), 10, PreyRenewal::None);
    client.tell(1, any(&[1]), 10, PreyRenewal::None);
    assert!(!client.stage.is_true("prey.second.is-picked"));
}

#[test]
fn among_all_the_creatures_they_are_found_by_name() {
    let mut client = Client::opened(9, [any(&[3, 1, 2, 4, 900]), PreyState::Inactive, PreyState::Inactive]);
    assert_eq!(client.texts("prey.first.names", "name"), ["Bear", "Cave Rat", "Rat", "Spider"]);
    client.stage.change("prey-choice.picked", 3_u32.into());
    client.step();
    assert_eq!(client.stage.text("prey.first.caption"), "Selected: Spider");
    client.stage.change("prey-choice.filter.first", " RAT".into());
    client.step();
    assert_eq!(client.texts("prey.first.names", "name"), ["Cave Rat", "Rat"]);
    assert!(!client.stage.is_true("prey.first.is-picked"));
    // The arrows, while the pointer is over the names.
    client.stage.point("#prey .first .prey-names").unwrap();
    assert!(Preys::key(KeyCode::ArrowDown, &mut client.stage));
    client.step();
    assert!(Preys::key(KeyCode::ArrowDown, &mut client.stage));
    client.step();
    assert_eq!(client.click("#prey .first .prey-confirm"), asks(0, PreyRequest::ChooseAny(1)));
    assert!(!Preys::key(KeyCode::ArrowDown, &mut client.stage));
}

#[test]
fn nothing_is_paid_without_a_question() {
    let mut client = Client::opened(5, [active(60), PreyState::Inactive, PreyState::Inactive]);
    assert_eq!(client.click("#prey .first .prey-list-roll"), []);
    assert_eq!(client.asked(), "list");
    client.click("#prey-question #no");
    assert_eq!(client.asked(), "");
    client.click("#prey .first .prey-any-roll");
    assert_eq!(client.asked(), "last-cards");
    assert_eq!(client.click("#prey-question #yes"), asks(0, PreyRequest::Any));
    assert_eq!(client.asked(), "");
    client.click("#prey .first .prey-bonus-roll");
    assert_eq!(client.asked(), "cards");
    assert_eq!(client.click("#prey-question #yes"), asks(0, PreyRequest::Bonus));
    // Without an active prey there is no bonus to change.
    client.click("#prey .second .prey-bonus-roll");
    assert_eq!(client.asked(), "");
}

#[test]
fn a_free_list_is_told_while_the_time_passes() {
    let mut client = Client::opened(0, [PreyState::Inactive, PreyState::Inactive, PreyState::Inactive]);
    assert_eq!(client.stage.text("prey.first.free"), "02:00");
    client.now = client.preys.wake_at().unwrap();
    client.step();
    assert_eq!(client.stage.text("prey.first.free"), "01:59");
    client.now += Duration::from_secs(7_150);
    client.step();
    assert_eq!(client.stage.text("prey.first.free"), "< 1 min");
    client.now += Duration::from_secs(60);
    client.step();
    assert_eq!((client.stage.text("prey.first.free"), client.preys.wake_at()), ("Free".into(), None));
    client.click("#prey .first .prey-list-roll");
    assert_eq!(client.asked(), "free-list");
}

#[test]
fn the_marks_wait_for_the_server() {
    let mut client = Client::opened(9, [active(60), PreyState::Inactive, PreyState::Inactive]);
    assert_eq!(client.click("#prey .first .prey-lock checkbox"), []);
    assert_eq!(client.asked(), "renewal");
    assert!(!client.stage.is_true("prey.first.renews-lock"));
    assert_eq!(client.click("#prey-question #yes"), asks(0, PreyRequest::Renew(PreyRenewal::Lock)));
    client.tell(0, active(60), 10, PreyRenewal::Lock);
    assert!(client.stage.is_true("prey.first.renews-lock"));
    // To stop costs nothing.
    assert_eq!(client.click("#prey .first .prey-lock checkbox"), asks(0, PreyRequest::Renew(PreyRenewal::None)));
    assert_eq!(client.asked(), "");
    assert!(client.stage.is_true("prey.first.renews-lock"));
}

#[test]
fn what_the_pointer_is_over_is_explained() {
    let mut client = Client::opened(0, [active(5_000), nine(Some(BONUS)), PreyState::Locked { only_store: false }]);
    assert_eq!(
        client.explained("#prey .first .prey-monster"),
        [
            "Creature: Dragon\nDuration: 01:23\nValue: ★★★★★★★☆☆☆\nType: Bonus XP",
            "Killing your prey creature gives +25% extra XP."
        ]
    );
    assert!(client.explained("#prey .first .prey-free")[0].contains("02:00"));
    assert_eq!(client.explained("#prey .first .prey-auto-bonus").len(), 3);
    assert!(client.explained("#prey .second .prey-creatures")[0].ends_with("+25% Bonus XP."));
    assert!(client.explained("#prey .third .prey-by-premium")[0].contains("Premium"));
    assert_eq!(client.explained("#prey .first .prey-any-roll").len(), 2);
    assert_eq!(client.texts("prey.words", "kind"), ["store", "plain"]);
    assert_eq!(client.explained("#prey #close"), [""; 0]);
}

#[test]
fn a_beginner_is_told_why_there_is_none() {
    let mut client = Client::new();
    client.stage.open_window(WINDOW);
    client.step();
    assert_eq!(client.asked(), "not-yet");
    assert!(!client.stage.interface.is_open(WINDOW));
    client.click("#prey-question #ok");
    client.preys.is_allowed = true;
    client.stage.open_window(WINDOW);
    client.step();
    assert_eq!(client.asked(), "not-loaded");
}

#[test]
fn the_ones_that_are_open_stay_at_the_side() {
    let mut client = Client::opened(0, [active(3_600), nine(None), PreyState::Locked { only_store: false }]);
    client.stage.close(WINDOW);
    client.stage.open_window(tracker::WINDOW);
    client.tell(0, active(3_600), 10, PreyRenewal::Bonus);
    assert_eq!(client.texts("kill-tracker.preys", "name"), ["Dragon", "Inactive"]);
    assert_eq!(client.texts("kill-tracker.preys", "renewal"), ["bonus-failing", "none"]);
    client.hear(PreyNews::Left { slot: 0, seconds: 1_800 });
    let Value::List(rows) = client.stage.value("kill-tracker.preys") else { panic!("no rows") };
    assert_eq!(rows[0].get("percent"), Some(&Value::Number(25.0)));
    client.click("#kill-tracker .hunted-prey");
    assert!(client.stage.interface.is_open(WINDOW));
}

#[test]
fn what_is_not_one_of_the_three_is_ignored() {
    let mut client = Client::opened(9, [nine(None), PreyState::Inactive, PreyState::Inactive]);
    client.tell(7, active(1), 0, PreyRenewal::None);
    client.hear(PreyNews::Left { slot: 200, seconds: 9 });
    for picked in [EACH * 9 + 1, 50, u32::MAX] {
        client.stage.change("prey-choice.picked", picked.into());
        assert_eq!(client.step(), []);
        assert!(!client.stage.is_true("prey.first.is-picked"));
    }
    for wanted in ["list", "any", "bonus", "confirm"] {
        client.stage.change(&format!("prey-choice.{wanted}"), 99_u32.into());
        assert_eq!(client.step(), []);
        assert_eq!(client.asked(), "");
    }
}

#[test]
fn whether_there_are_preys_comes_with_the_character() {
    let mut preys = Preys::default();
    let standing = Standing { has_prey: true, ..Standing::default() };
    preys.hear(&Message::Standing(standing), Instant::now());
    assert!(preys.is_allowed);
}
