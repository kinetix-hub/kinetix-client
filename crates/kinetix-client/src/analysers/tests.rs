// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::path::PathBuf;
use std::rc::Rc;

use kinetix_protocol::{Hunter, Item, MarketPrice, Outfit};
use kinetix_script::{Command, GameCommand};

use super::*;
use crate::arguments::Arguments;
use crate::settings::Kept;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const COIN: u16 = 1;
const VIAL: u16 = 2;

/// A pile that some NPC buys for 9, and a vial that one sells for 60.
fn files() -> Appearances {
    let object = |id: u16, counted: &[u8], offer: &[u8], name: &str| {
        let offer = [&[0xC2, 2, offer.len() as u8], offer].concat();
        let flags = [counted, &offer].concat();
        let picture = [0x12, 4, 0x1A, 2, 40, 1];
        let name = [&[0x22, name.len() as u8], name.as_bytes()].concat();
        let inside = [&[8, id as u8][..], &picture, &[0x1A, flags.len() as u8], &flags, &name].concat();
        [vec![0x0A, inside.len() as u8], inside].concat()
    };
    let all = [object(COIN, &[6 << 3, 1], &[32, 9], "coin"), object(VIAL, &[], &[24, 60], "vial")];
    Appearances::read(&all.concat()).unwrap()
}

struct Hunting {
    stage: Stage,
    state: State,
    files: Appearances,
    analysers: Analysers,
    layouts: Layouts,
    now: Instant,
}

impl Hunting {
    fn new(kept: Option<Kept>, windows: &[&str]) -> Self {
        let mut given = ["--root", PROJECT, "--language", "en"].map(str::to_owned).to_vec();
        given.extend(windows.iter().flat_map(|window| ["--open".to_owned(), (*window).to_owned()]));
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 1400, 1.0);
        stage.change(DATA, Value::Nil);
        Rc::make_mut(&mut stage.prices).files = Rc::new(files());
        let mut layouts = Layouts::new(kept);
        layouts.enter("Ana", &mut stage);
        let (analysers, state) = (Analysers::default(), State::default());
        let now = analysers.start + Duration::from_secs(1);
        let mut new = Self { stage, state, files: files(), analysers, layouts, now };
        new.analysers.open(&mut new.stage, &new.layouts);
        new.step(0);
        new
    }

    fn hear(&mut self, message: Message) {
        if let Message::MarketPrices(prices) = &message {
            Rc::make_mut(&mut self.stage.prices).learn(prices);
        }
        self.analysers.hear(&message, self.now);
    }

    fn step(&mut self, seconds: u64) -> (Vec<Order>, Vec<String>) {
        self.now += Duration::from_secs(seconds);
        self.stage.update();
        let (mut orders, mut told) = (Vec::new(), Vec::new());
        for request in std::mem::take(&mut self.stage.requests) {
            if let Command::Game(GameCommand::Analyser(step)) = request {
                let (asked, said) = self.analysers.obey(step, &self.state, &self.stage, &self.layouts);
                orders.extend(asked);
                told.extend(said);
            }
        }
        self.analysers.update(self.now, &self.state, &self.files, &mut self.stage, &self.layouts);
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.problem(), None);
        (orders, told)
    }

    /// Chooses something in the menu of a window.
    fn choose(&mut self, window: &str, entry: &str) -> (Vec<Order>, Vec<String>) {
        self.stage.click(&format!("#{window} .menu")).unwrap();
        self.step(0);
        let is_it = |place: &usize| {
            let name = self.stage.text(&format!("menu.entries.{place}.key"));
            self.stage.interface.translate(&name, &[]) == entry
        };
        let place = (0..20).find(is_it).unwrap_or_else(|| panic!("{entry}"));
        let area = self.stage.interface.areas("#context-menu .entry", 20)[place];
        self.stage.interface.pointer_moved(area.x + 20.0, area.y + area.height / 2.0);
        self.stage.interface.pointer_pressed();
        self.stage.interface.pointer_released();
        self.step(0)
    }

    fn number(&self, path: &str) -> f64 {
        self.stage.number(&format!("{DATA}.{path}")).unwrap_or_else(|| panic!("{path}"))
    }

    fn texts(&self) -> String {
        self.stage.interface.texts().collect::<Vec<_>>().join("\n")
    }
}

fn found(id: u16, amount: u8, name: &str) -> Message {
    Message::Hunted(Hunted::Looted { item: Item { id, amount, ..Item::default() }, name: name.into() })
}

#[test]
fn a_hunt_is_added_up() {
    let mut hunting = Hunting::new(None, &["hunt-analyser", "loot-analyser", "supply-analyser"]);
    assert!(hunting.analysers.wake_at().is_none() && hunting.texts().contains("None"));
    hunting.hear(Message::Experience { raw: 100, total: 150 });
    hunting.hear(found(COIN, 20, "coin"));
    // The number of what is not a pile is which liquid it has.
    hunting.hear(found(VIAL, 10, "vial"));
    hunting.hear(Message::Hunted(Hunted::Used(VIAL)));
    hunting.hear(Message::Hunted(Hunted::Dealt { physical: 30, other: 12, element: 1 }));
    hunting.hear(Message::Hunted(Hunted::Healed(70)));
    let killed = Hunted::Killed { name: "rat".into(), look: Outfit::default(), left: vec![] };
    hunting.hear(Message::Hunted(killed));
    hunting.step(1800);
    assert!(hunting.analysers.wake_at().is_some());
    let shown =
        ["hunt.loot", "hunt.supplies", "hunt.balance", "hunt.damage", "hunt.healing", "hunt.damage-for-an-hour"];
    assert_eq!(shown.map(|path| hunting.number(path)), [180.0, 60.0, 120.0, 42.0, 70.0, 84.0]);
    let texts = hunting.texts();
    for part in ["00:30h", "1x rat", "20x coin", "1x vial", "Loot Analyser"] {
        assert!(texts.contains(part), "{part} in {texts}");
    }
    assert_eq!([hunting.number("loot.total"), hunting.number("supplies.total")], [180.0, 60.0]);
    // What nobody pays for is worth nothing, until the player wants to sell it in the market.
    let price = MarketPrice { item: VIAL, tier: None, price: 1000 };
    hunting.hear(Message::MarketPrices(vec![price]));
    hunting.step(0);
    assert_eq!(hunting.number("loot.total"), 180.0);
    Rc::make_mut(&mut hunting.stage.prices).choose_market(VIAL, true, &hunting.layouts);
    hunting.step(0);
    assert_eq!([hunting.number("loot.total"), hunting.number("supplies.total")], [1180.0, 60.0]);
    // Each window forgets only what is its own.
    hunting.choose("loot-analyser", "Reset Data");
    assert_eq!([hunting.number("loot.total"), hunting.number("hunt.loot")], [0.0, 1180.0]);
    hunting.choose("hunt-analyser", "Start New Session");
    assert_eq!([hunting.number("hunt.loot"), hunting.number("supplies.total")], [0.0, 60.0]);
}

#[test]
fn the_choices_and_the_records_stay() {
    let folder: PathBuf = std::env::temp_dir().join(format!("kinetix-analysers-{}", std::process::id()));
    let kept = || Some(Kept::open(Some(folder.clone())));
    let mut hunting = Hunting::new(kept(), &["impact-analyser", "hunt-analyser"]);
    hunting.hear(Message::Hunted(Hunted::Dealt { physical: 300, other: 45, element: 1 }));
    hunting.step(1);
    assert_eq!([hunting.number("damage.record"), hunting.number("damage.total")], [345.0, 345.0]);
    assert!(hunting.texts().contains("Target-DPS") && hunting.stage.value("analysers.graphs.damage") != Value::Nil);
    hunting.choose("impact-analyser", "DPS Graph");
    hunting.choose("impact-analyser", "DPS Gauge");
    assert!(!hunting.texts().contains("Target-DPS"));
    assert_eq!(hunting.stage.value("analysers.graphs.damage"), Value::Nil);
    hunting.choose("impact-analyser", "Set HPS Target");
    assert!(hunting.texts().contains("How much do you want to heal"));
    hunting.stage.change("analyser-target.text", "none".into());
    hunting.stage.click("#analyser-target #ok").unwrap();
    hunting.step(0);
    assert!(hunting.stage.interface.is_open(TARGET));
    hunting.stage.change("analyser-target.text", "250".into());
    hunting.stage.click("#analyser-target #ok").unwrap();
    hunting.step(0);
    assert!(!hunting.stage.interface.is_open(TARGET) && hunting.number("healing.gauge.target") == 250.0);
    let (_, told) = hunting.choose("hunt-analyser", "Export to Json");
    assert!(told[0].contains("Hunting_Session_"), "{told:?}");
    let files: Vec<_> = std::fs::read_dir(folder.join(FOLDER)).unwrap().collect();
    let text = std::fs::read_to_string(files[0].as_ref().unwrap().path()).unwrap();
    assert!(files.len() == 1 && text.contains("\"Damage\": \"345\""), "{text}");

    let mut again = Hunting::new(kept(), &["impact-analyser"]);
    let shown = [again.number("damage.record"), again.number("damage.total"), again.number("healing.gauge.target")];
    assert_eq!(shown, [345.0, 0.0, 250.0]);
    assert!(!again.texts().contains("Target-DPS"));
    again.choose("impact-analyser", "Reset All-Time High");
    again.step(2);
    drop(again);
    assert_eq!(Hunting::new(kept(), &[]).number("damage.record"), 0.0);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn who_hit_the_character_is_told_and_opens() {
    let mut hunting = Hunting::new(None, &["input-analyser"]);
    let hit = |amount, element, from: &str| Message::Hunted(Hunted::Taken { amount, element, from: from.into() });
    for message in [hit(75, 1, "dragon"), hit(20, 0, "dragon"), hit(5, 0, "")] {
        hunting.hear(message);
    }
    hunting.step(0);
    hunting.step(1);
    let texts = hunting.texts();
    for part in ["75 (75.0%)", "25 (25.0%)", "dragon", "95.0%", "(other)", "5.0%"] {
        assert!(texts.contains(part), "{part} in {texts}");
    }
    // Without them the names are where they can be pressed.
    hunting.choose("input-analyser", "Show Damage Graph");
    hunting.choose("input-analyser", "Show Damage Types");
    hunting.stage.click("#input-analyser .who").unwrap();
    hunting.step(1);
    assert!(hunting.texts().contains("75 (78.9%)"));
    hunting.stage.click("#input-analyser .who").unwrap();
    hunting.step(1);
    assert!(!hunting.texts().contains("75 (78.9%)"));
    // Five minutes later only the session knows it.
    hunting.step(301);
    assert!(hunting.texts().contains("No data"));
    hunting.choose("input-analyser", "Show Session Values");
    assert_eq!(hunting.number("received.total"), 100.0);
}

#[test]
fn the_hunt_of_a_party_keeps_the_names() {
    let mut hunting = Hunting::new(None, &["party-hunt", "analytics-selector"]);
    let hunter =
        |number, name: &str, loot| Hunter { number, name: name.into(), is_in_party: true, loot, ..Hunter::default() };
    let party =
        |hunters| Message::PartyHunt(Box::new(PartyHunt { seconds: 3700, leader: 7, is_by_leader: false, hunters }));
    hunting.hear(party(vec![hunter(7, "Ana", 5000), hunter(8, "Bruno", 100), hunter(0, "", 1)]));
    hunting.hear(party(vec![hunter(7, "", 6000), hunter(8, "", 100), hunter(0, "", 1)]));
    hunting.step(1);
    let texts = hunting.texts();
    for part in ["01:01h", "Ana", "Bruno", "6,101", "(others)", "Market"] {
        assert!(texts.contains(part), "{part} in {texts}");
    }
    // Who is not in a party has only the last one, and prices are of the leader.
    hunting.choose("party-hunt", "Reset Data of Last Session");
    assert!(!hunting.texts().contains("Bruno"));
    let step = AnalyserStep::PriceByLeader(true);
    let (orders, _) = hunting.analysers.obey(step, &hunting.state, &hunting.stage, &hunting.layouts);
    assert_eq!(orders, []);
    assert_eq!(hunting.analysers.own_prices(&hunting.stage.prices), [(VIAL, 60), (COIN, 9)]);

    hunting.stage.click("#analytics-selector button").unwrap();
    hunting.step(0);
    assert!(hunting.stage.interface.is_open("hunt-analyser") && hunting.stage.is_true("analysers.buttons.0.is-open"));
    hunting.stage.click("#analytics-selector button").unwrap();
    hunting.step(0);
    assert!(!hunting.stage.interface.is_open("hunt-analyser"));
    hunting.analysers.close(&mut hunting.stage);
    assert_eq!(hunting.stage.value(DATA), Value::Nil);
}

mod drops;
