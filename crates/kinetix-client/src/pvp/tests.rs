// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_protocol::{Blessing, Chances};
use kinetix_script::{Command, GameCommand};

use super::*;
use crate::arguments::Arguments;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

struct Seen {
    stage: Stage,
    state: State,
    pvp: Pvp,
}

impl Seen {
    fn new(language: &str, window: &str) -> Self {
        let given = ["--root", PROJECT, "--language", language, "--open", window].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1280, 720, 1.0);
        for data in [DATA, WINDOW] {
            stage.change(data, Value::Nil);
        }
        let mut seen = Self { stage, state: State::default(), pvp: Pvp::default() };
        seen.step();
        seen
    }

    fn hear(&mut self, message: Message) {
        self.pvp.hear(&message);
        self.state.apply(&message, &|_| false).unwrap();
        self.step();
    }

    fn step(&mut self) {
        self.pvp.update(&self.state, &mut self.stage);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.interface.problems().next(), None);
    }

    fn texts(&self) -> String {
        self.stage.interface.texts().collect::<Vec<_>>().join("\n")
    }
}

fn unjust(progress: [u8; 3], left: [u8; 3], skull_days: u8) -> Message {
    let times = std::array::from_fn(|time| Unjustified { progress: progress[time], left: left[time] });
    Message::Unjust(Unjust { times, skull_days })
}

fn blessings() -> Blessings {
    let one = |id, charges| Blessing { id, charges, from_store: 0 };
    Blessings {
        all: vec![one(1, 0), one(2, 1), one(64, 0), one(4096, 3)],
        is_promoted: true,
        promotion: 30,
        saved_from_players: (48, 70),
        saved_from_monsters: 48,
        against_players: Chances { container: 7.0, items: 0.7 },
        against_monsters: Chances { container: 7.0, items: 0.7 },
        ..Blessings::default()
    }
}

#[test]
fn the_bars_tell_how_close_the_next_skull_is() {
    let mut seen = Seen::new("en", UNJUST);
    seen.hear(unjust([100, 50, 0], [0, 2, 3], 0));
    seen.hear(Message::OpenFights(3));
    let of = |seen: &Seen, time: u8, part: &str| seen.stage.text(&format!("pvp.times.{time}.{part}"));
    let shown = [0, 1, 2].map(|time| (of(&seen, time, "filled"), of(&seen, time, "color")));
    let expected = [("69", "red"), ("35", "yellow"), ("0", "green")];
    assert_eq!(shown, expected.map(|(filled, color)| (filled.to_owned(), color.to_owned())));
    assert!(seen.texts().contains("Open: 3") && !seen.texts().contains("day"));
    assert_eq!(seen.stage.interface.areas("#unjust-points .fill", 9).len(), 3);

    seen.hear(unjust([0; 3], [1; 3], 1));
    assert!(seen.texts().contains("1 day") && !seen.texts().contains("1 days"));
    seen.stage.point("#unjust-points .time").unwrap();
    seen.stage.update();
    assert!(seen.texts().contains("UPs gained in 24h. 1 full kill left."));
}

#[test]
fn the_button_says_which_blessings_there_are() {
    let mut seen = Seen::new("en", "inventory");
    assert_eq!((seen.stage.text("pvp.blessed"), seen.stage.value("pvp.blessings")), ("grey".into(), Value::Nil));
    seen.hear(Message::Blessed(Blessed { marks: 2 | 64, level: BlessedLevel::Gold }));
    seen.stage.point("#inventory .blessings").unwrap();
    seen.stage.update();
    assert!(seen.texts().contains("Twist of Fate\nEmbrace of Tibia"), "{}", seen.texts());
    seen.stage.click("#inventory .blessings").unwrap();
    seen.stage.update();
    assert_eq!(seen.stage.requests, [Command::Game(GameCommand::AskBlessings)]);
    // The words follow the language.
    seen.stage.set_language("pt");
    seen.step();
    assert!(seen.stage.text("pvp.blessings").starts_with("Você está"));
}

#[test]
fn the_window_opens_when_the_server_answers() {
    for language in ["en", "pt"] {
        let mut seen = Seen::new(language, "splitter");
        assert!(!seen.stage.interface.is_open(WINDOW));
        seen.hear(Message::Blessings(Box::new(blessings())));
        assert!(seen.stage.interface.is_open(WINDOW));
        // One that this client does not know, and the one of who begins, have no place in it.
        assert_eq!(seen.stage.interface.areas("#blessings .place", 9).len(), 2);
        assert_eq!(seen.stage.interface.areas("#blessings .store", 9).len(), 1);
        let texts = seen.texts();
        let decimal = if language == "en" { "0.7%" } else { "0,7%" };
        assert!(texts.contains(decimal) && texts.contains("70%") && !texts.contains("blessings."), "{texts}");
        seen.stage.click("#blessings #close").unwrap();
        seen.step();
        assert!(!seen.stage.interface.is_open(WINDOW));
    }
}

#[test]
fn every_cost_has_its_words() {
    let kinds = |blessings: &Blessings, has_premium| {
        let value = described(blessings, has_premium);
        let Some(Value::List(costs)) = value.get("costs") else { panic!("{value:?}") };
        let kinds: Vec<_> = costs.iter().map(|cost| cost.get("kind").unwrap().to_string()).collect();
        (value.get("status").unwrap().to_string(), kinds)
    };
    let (status, all) = kinds(&blessings(), true);
    assert_eq!(
        (status.as_str(), all),
        ("has-both", ["players-range", "monsters", "container", "items"].map(String::from).into())
    );
    let lost = Chances { container: 100.0, items: 100.0 };
    let mut other = Blessings {
        all: vec![Blessing { id: 1, charges: 1, from_store: 0 }],
        is_promoted: false,
        saved_from_players: (8, 8),
        against_players: lost,
        has_amulet: true,
        ..blessings()
    };
    let expected = ["players", "monsters", "container-each", "items-each", "adventurer", "amulet"];
    assert_eq!(kinds(&other, false), ("lacks-both".into(), expected.map(String::from).into()));
    other.has_skull = true;
    assert_eq!(kinds(&other, true).0, "lacks-promotion");
    assert_eq!(kinds(&other, true).1[5..], ["amulet-off", "skull"]);

    for language in ["en", "pt"] {
        let mut seen = Seen::new(language, "splitter");
        for (has_skull, is_promoted) in [(false, false), (true, true)] {
            seen.hear(Message::Blessings(Box::new(Blessings { has_skull, is_promoted, ..other.clone() })));
            assert!(!seen.texts().contains("blessings."), "{}", seen.texts());
        }
    }
}

#[test]
fn the_past_covers_the_rest_without_changing_the_window() {
    let mut seen = Seen::new("en", "splitter");
    let past = [("Twist of Fate received", true), ("Twist of Fate lost", false)];
    let past = past.map(|(text, is_gain)| BlessingEvent { at: 1_767_190_000, is_gain, text: text.into() });
    seen.hear(Message::Blessings(Box::new(Blessings { past: past.into(), ..blessings() })));
    let before = seen.stage.interface.window_area(WINDOW);
    assert!(!seen.texts().contains("received"));
    seen.stage.click("#blessings #past").unwrap();
    seen.step();
    assert!(
        seen.texts().contains("Twist of Fate received") && seen.texts().contains("2025-12-31, "),
        "{}",
        seen.texts()
    );
    assert_eq!(seen.stage.interface.areas("#blessings .event.loss", 9).len(), 1);
    assert_eq!(seen.stage.interface.window_area(WINDOW), before);
    seen.stage.click("#blessings #now").unwrap();
    seen.step();
    assert!(!seen.texts().contains("received"));
    // Nothing of it stays for who plays next.
    seen.pvp.close(&mut seen.stage);
    assert!(seen.stage.value(WINDOW) == Value::Nil && seen.stage.value(DATA) == Value::Nil);
}
