// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_bot::{PotionRow, SpellRow, Watched, When};
use kinetix_core::Position;
use kinetix_protocol::{Carried, Greeting, Message, Player, Standing};

use super::*;
use crate::arguments::Arguments;
use crate::settings::Kept;
use crate::spell_list::open_spells;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const OWN: u32 = 1;
const POTION: u16 = 266;
const LIGHT_HEALING: u16 = 1;
const PROTECTED: u64 = 1 << 14;

struct Playing {
    stage: Stage,
    state: State,
    files: Appearances,
    waits: Waits,
    layouts: Layouts,
    runner: Runner,
    now: Instant,
}

impl Playing {
    fn new(kept: Option<Kept>, language: &str) -> Self {
        let given = ["--root", PROJECT, "--language", language].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        let mut layouts = Layouts::new(kept);
        layouts.enter("Ana", &mut stage);
        let mut new = Self {
            stage,
            state: State::default(),
            files: Appearances::read(&[]).unwrap(),
            waits: Waits::default(),
            layouts,
            runner: Runner::new(open_spells(PROJECT.as_ref())),
            now: Instant::now(),
        };
        new.hear(Message::Greeting(Greeting {
            player: OWN,
            beat: 50,
            speed: [857.36, 261.29, -4795.01],
            changes_pvp_frame: false,
            has_expert_mode: false,
            store_images: String::new(),
            coins_in_a_pack: 25,
            chooses_who_finds: false,
        }));
        new.hear(Message::Map { center: Position { x: 100, y: 100, z: 7 }, tiles: Vec::new() });
        new.hear(Message::Standing(Standing { has_premium: true, vocation: 14, has_shield: true }));
        new.hear(Message::Spells(vec![LIGHT_HEALING, 2]));
        new.hear(Message::Belongings(vec![Carried { id: POTION, tier: 0, amount: 12 }]));
        new.live(200);
        new.runner.open(&mut new.stage, &new.layouts);
        new.step();
        assert!(!new.is_open(chooser::WINDOW));
        new
    }

    fn hear(&mut self, message: Message) {
        self.state.apply(&message, &|_| false).unwrap();
        self.waits.hear(&message, self.now);
    }

    fn live(&mut self, health: u32) {
        let player = Player { health, most_health: 200, mana: 100, most_mana: 100, level: 30, ..Player::default() };
        self.hear(Message::Player(player));
    }

    /// What it asks for, all of it accepted.
    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let game = (&self.state, &self.files, &self.waits);
        let wanted = self.runner.update(self.now, game, &mut self.stage, &self.layouts);
        wanted.iter().for_each(|(doing, _)| self.runner.did(doing, self.now, &self.files));
        self.stage.update();
        self.stage.paint(|_| {});
        assert_eq!(self.stage.interface.problems().next(), None);
        wanted.into_iter().map(|(_, order)| order).collect()
    }

    fn click(&mut self, selector: &str, place: usize) -> Vec<Order> {
        let areas = self.stage.interface.areas(selector, 100);
        let area = areas.get(place).unwrap_or_else(|| panic!("{selector}"));
        self.stage.interface.pointer_moved(area.x + area.width / 2.0, area.y + area.height / 2.0);
        self.stage.interface.pointer_pressed();
        self.stage.interface.pointer_released();
        self.step()
    }

    fn agree(&mut self) {
        Runner::toggle(&mut self.stage);
        self.step();
        assert!(self.stage.interface.is_open(TERMS) && !self.stage.is_true(ON));
        self.click("#go-on", 0);
        assert!(self.stage.interface.is_open(TERMS), "it was not read yet");
        self.click("#bot-terms checkbox", 0);
        self.click("#go-on", 0);
        assert!(!self.stage.interface.is_open(TERMS) && self.stage.is_true(ON));
    }

    fn is_open(&self, window: &str) -> bool {
        self.stage.interface.is_open(window)
    }

    fn state(&self) -> String {
        self.stage.text("bot.state")
    }

    fn texts(&self) -> String {
        self.stage.interface.texts().collect::<Vec<_>>().join("\n")
    }
}

fn cast(words: &str) -> Order {
    Order::Cast { words: words.into(), aim: Aim::Ahead }
}

#[test]
fn it_only_plays_after_the_player_agrees_and_chooses() {
    let mut playing = Playing::new(None, "en");
    playing.live(50);
    assert_eq!(playing.step(), []);
    playing.agree();
    assert!(playing.is_open(STATUS));
    assert_eq!((playing.step(), playing.state()), (vec![], "idle".to_owned()));

    playing.stage.open_window(WINDOW);
    playing.step();
    playing.click("bot-row .slot", 0);
    assert!(playing.is_open(chooser::WINDOW));
    playing.step();
    // Only what a druid has: neither the one of the knights nor the one that is for someone else.
    let texts = playing.texts();
    assert!(texts.contains("Light Healing") && !texts.contains("Wound Cleansing") && !texts.contains("exura sio"));
    let first = playing.click("#bot-choice .entry", 0);
    assert_eq!((first, playing.is_open(chooser::WINDOW)), (vec![], false));
    assert_ne!(playing.stage.number("layout.bot.heal-1.choice"), Some(0.0));
    playing.stage.change("layout.bot.heal-1.choice", u32::from(LIGHT_HEALING).into());
    // Turning it on is enough.
    assert_eq!(playing.click("bot-row checkbox", 0), [cast("exura")]);
    assert_eq!((playing.step(), playing.state()), (vec![], "on".to_owned()));
    assert!(playing.texts().contains("Last: exura"));
}

#[test]
fn a_potion_is_used_from_wherever_it_is() {
    let mut playing = Playing::new(None, "en");
    playing.agree();
    playing.stage.change("layout.bot.potion-3.on", true.into());
    playing.stage.open_window(WINDOW);
    playing.step();
    assert!(playing.texts().contains("Nothing was chosen."));
    // The third one looks at the mana, until a potion for the life is chosen.
    playing.stage.change("bot-choice.row", "potion-3".into());
    playing.step();
    playing.stage.change("bot-choice.picked", u32::from(POTION).into());
    playing.step();
    assert_eq!(playing.stage.text("layout.bot.potion-3.watches"), "life");
    assert!(playing.texts().contains("You carry 12") && !playing.texts().contains("Nothing was chosen."));
    playing.live(90);
    let what = Target { spot: ANYWHERE, id: POTION };
    assert_eq!(playing.step(), [Order::UseOn { what, creature: OWN }]);
    assert!(playing.runner.wake_at().is_some());
    // The server says how long things wait, and then it is used again.
    playing.hear(Message::UseWaits(500));
    assert_eq!(playing.step(), []);
    playing.now += Duration::from_millis(500);
    assert_eq!(playing.step().len(), 1);
    playing.hear(Message::Belongings(Vec::new()));
    playing.now += Duration::from_secs(5);
    assert_eq!(playing.step(), []);
    assert!(playing.texts().contains("Potion 3: You have none left."));
}

#[test]
fn it_is_off_after_a_death_and_the_panel_is_there_while_it_is_on() {
    let mut playing = Playing::new(None, "en");
    playing.agree();
    playing.stage.close(STATUS);
    playing.step();
    assert!(playing.is_open(STATUS));
    assert!(playing.runner.stop("died", &mut playing.stage) && !playing.runner.stop("died", &mut playing.stage));
    playing.step();
    assert_eq!((playing.state(), playing.stage.is_true(ON)), ("died".to_owned(), false));
    assert!(playing.texts().contains("Stopped: your character died."));
    // The player says so again, and that it was agreed is known.
    Runner::toggle(&mut playing.stage);
    playing.step();
    assert_eq!(playing.state(), "idle");
    playing.runner.close(&mut playing.stage);
    assert!(!playing.is_open(STATUS) && playing.stage.value(DATA) == Value::Nil && playing.step().is_empty());
}

#[test]
fn what_was_chosen_is_kept_but_it_begins_off() {
    let folder = std::env::temp_dir().join(format!("kinetix-bot-{}", std::process::id()));
    let kept = || Some(Kept::open(Some(folder.clone())));
    let mut playing = Playing::new(kept(), "en");
    playing.agree();
    for (name, value) in [("shield.on", true.into()), ("shield.below", 45.0.into()), ("friend.who", "names".into())] {
        playing.stage.change(&format!("{CHOICES}.{name}"), value);
    }
    playing.stage.change("layout.bot.friend.names", " Ana ,,Bruno".into());
    playing.step();
    let healing = playing.runner.healing.clone();
    let mut again = Playing::new(kept(), "pt");
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(again.runner.healing, healing);
    assert_eq!(again.stage.text("layout.bot.friend.names"), "Ana, Bruno");
    assert!(!again.stage.is_true(ON) && again.runner.has_agreed);
    // Not in a protection zone.
    again.hear(Message::Spells(vec![44]));
    again.hear(Message::Conditions { marks: PROTECTED, taint: 0 });
    Runner::toggle(&mut again.stage);
    assert_eq!(again.step(), []);
    again.hear(Message::Conditions { marks: 0, taint: 0 });
    assert_eq!(again.step(), [cast("utamo vita")]);
}

#[test]
fn a_bad_file_is_as_the_beginning() {
    let read = |text: &str| choices::open(Some(toml::from_str(text).unwrap()));
    assert_eq!(read("format = 2\n[heal-1]\non = true"), choices::first());
    let odd = "format = 1\nheal-2 = 3\n[heal-1]\non = 5\nbelow = 900\nchoice = -4\n[potion-1]\nwatches = 'x'\n\
               [support]\nwhen = 'monsters'\nmonsters = 'many'\n[shield]\non = true\nbelow = nan";
    let odd = read(odd);
    assert_eq!(odd.spells[0], SpellRow { limit: kinetix_bot::Limit { is_on: false, below: 99 }, spell: None });
    assert_eq!(odd.spells[1..], choices::first().spells[1..]);
    assert!(matches!(odd.potions[0], PotionRow { potion: None, watches: Watched::Life, .. }));
    assert_eq!((odd.support.when, odd.shield.below, odd.shield.is_on), (When::Monsters(2), 30, true));
    // What is kept is read as it was.
    let healing = Healing { haste: (true, true), ..odd };
    assert_eq!(choices::open(Some(choices::kept(&healing, true))), healing);
}
