// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The wheel with the real files and without a window.

mod bench;

use kinetix_protocol::{Greeting, SLICES, Standing, VESSELS, WheelAccess, WheelGem};

use super::*;
use crate::arguments::Arguments;
use crate::settings::Kept;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const OWN: u32 = 7;

struct Client {
    stage: Stage,
    game: Game,
    layouts: Layouts,
    destiny: Destiny,
}

fn points(all: &[(usize, u16)]) -> [u16; SLICES] {
    let mut points = [0; SLICES];
    for (slice, own) in all {
        points[slice - 1] = *own;
    }
    points
}

/// Of a sorcerer with 200 points, 125 of them in the slices.
fn wheel() -> Wheel {
    Wheel {
        access: WheelAccess::Change,
        level_points: 190,
        extra_points: 10,
        slices: points(&[(15, 50), (14, 75)]),
        vessels: [Some(3), None, None, None, None, None, None, None],
        gems: vec![
            WheelGem { id: 3, is_locked: false, quality: 0, mods: [1, 0, 0] },
            WheelGem { id: 4, is_locked: true, quality: 0, mods: [22, 0, 0] },
        ],
        ..view::empty(3)
    }
}

impl Client {
    fn new() -> Self {
        Self::keeping(None)
    }

    fn keeping(kept: Option<Kept>) -> Self {
        let given = ["--root", PROJECT, "--language", "en", "--open", "splitter"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 900, 1.0);
        for path in [DATA, CHOICE, dialogs::QUESTION, dialogs::NAMING] {
            stage.change(path, Value::Nil);
        }
        let mut game = Game::new(Rc::new(Appearances::read(&[]).unwrap()));
        let greeting = Greeting {
            player: OWN,
            beat: 50,
            speed: [857.36, 261.29, -4795.01],
            changes_pvp_frame: false,
            has_expert_mode: true,
            store_images: String::new(),
            coins_in_a_pack: 25,
            chooses_who_finds: false,
        };
        game.state.apply(&Message::Greeting(greeting), &|_| false).unwrap();
        let standing = Standing { vocation: 3, has_premium: true, ..Standing::default() };
        game.state.apply(&Message::Standing(standing), &|_| false).unwrap();
        let mut layouts = Layouts::new(kept);
        layouts.enter("Ana", &mut stage);
        let mut client = Self { stage, game, layouts, destiny: Destiny::default() };
        client.destiny.open(&client.layouts);
        client
    }

    fn opened() -> Self {
        let mut client = Self::new();
        client.open();
        client
    }

    fn open(&mut self) {
        let client = self;
        client.stage.open_window(WINDOW);
        assert_eq!(client.step(), [Order::Wheel(Box::new(WheelRequest::Ask(OWN)))]);
        client.tell(OWN, Some(wheel()));
    }

    fn step(&mut self) -> Vec<Order> {
        self.stage.update();
        let orders = self.destiny.update(Instant::now(), &self.game, &mut self.stage, &self.layouts);
        self.stage.update();
        assert_eq!(self.stage.problem(), None);
        orders
    }

    fn tell(&mut self, player: u32, wheel: Option<Wheel>) {
        self.destiny.hear(&Message::Wheel(Box::new(WheelNews::Told { player, wheel })));
        assert_eq!(self.step(), []);
    }

    fn choose(&mut self, name: &str, value: impl Into<Value>) -> Vec<Order> {
        self.stage.change(&choice(name), value.into());
        self.step()
    }

    fn text(&self, path: &str) -> String {
        self.stage.text(&format!("{DATA}.{path}"))
    }

    fn has(&self, window: &str) -> bool {
        self.stage.interface.is_open(window)
    }
}

fn applies(slices: [u16; SLICES]) -> Vec<Order> {
    let vessels: [Option<u16>; VESSELS] = wheel().vessels;
    vec![Order::Wheel(Box::new(WheelRequest::Apply { slices, vessels }))]
}

#[test]
fn points_are_put_and_only_then_sent() {
    let mut client = Client::opened();
    assert_eq!(client.text("points.text"), "75 / 200");
    assert_eq!(client.text("head.title"), "Wheel of Destiny");
    client.choose("slice", 8);
    assert_eq!(client.text("chosen.bar"), "0 / 75");
    client.choose("act", "more");
    assert_eq!(client.text("chosen.bar"), "1 / 75");
    client.choose("act", "more-all");
    assert_eq!(client.text("chosen.bar"), "75 / 75");
    assert!(client.stage.is_true("wheel.chosen.is-full") && client.stage.is_true("wheel.foot.is-dirty"));
    assert_eq!(client.text("chosen.more-why"), "This slice is already filled.");
    assert_eq!(client.text("points.text"), "0 / 200");
    let full = points(&[(15, 50), (14, 75), (9, 75)]);
    assert_eq!(client.choose("act", "apply"), applies(full));
    client.tell(OWN, Some(Wheel { slices: full, ..wheel() }));
    assert!(!client.stage.is_true("wheel.foot.is-dirty"));
    assert!(client.has(WINDOW));
}

#[test]
fn the_other_button_fills_and_empties() {
    let mut client = Client::opened();
    client.choose("turn", 13);
    assert_eq!(client.text("chosen.bar"), "0 / 75", "it was full");
    client.choose("turn", 13);
    assert_eq!(client.text("chosen.bar"), "75 / 75");
    client.choose("turn", 14);
    assert_eq!(client.text("chosen.bar"), "50 / 50", "the other one needs it");
    client.choose("turn", 999);
    client.choose("slice", 999);
    client.choose("large", 999);
    assert_eq!(client.choose("act", "reset"), []);
    assert_eq!(client.text("points.text"), "200 / 200");
}

#[test]
fn changes_are_not_lost_without_asking() {
    let mut client = Client::opened();
    client.choose("turn", 13);
    client.choose("act", "close");
    assert!(client.has(WINDOW) && client.has(dialogs::QUESTION));
    assert_eq!(client.choose("answer", "no"), []);
    assert!(!client.has(WINDOW) && !client.has(dialogs::QUESTION));
    client.step();

    let mut client = Client::opened();
    client.choose("turn", 13);
    client.choose("act", "close");
    assert_eq!(client.choose("answer", "yes"), applies(points(&[(15, 50)])));
    assert!(!client.has(WINDOW));

    let mut client = Client::opened();
    client.choose("act", "close");
    assert!(!client.has(WINDOW) && !client.has(dialogs::QUESTION), "nothing was changed");
}

#[test]
fn a_preset_is_made_renamed_and_deleted() {
    let mut client = Client::opened();
    assert_eq!(client.text("foot.preset"), "Default-Preset");
    client.choose("act", "delete");
    assert!(!client.has(dialogs::QUESTION), "it is the last one");
    client.choose("act", "new");
    assert!(client.has(dialogs::NAMING));
    client.choose("agreed", true);
    assert!(client.has(dialogs::NAMING), "it has no name");
    client.stage.change("wheel-preset.name", "Hunt".into());
    client.choose("agreed", true);
    assert!(!client.has(dialogs::NAMING));
    assert_eq!((client.text("foot.preset").as_str(), client.text("points.text").as_str()), ("Hunt", "200 / 200"));
    client.choose("act", "rename");
    client.stage.change("wheel-preset.name", "Default-Preset".into());
    client.choose("agreed", true);
    assert!(client.has(dialogs::NAMING), "the name is taken");
    client.stage.change("wheel-preset.name", "Boss".into());
    client.choose("agreed", true);
    assert_eq!(client.text("foot.preset"), "Boss");
    client.choose("turn", 14);
    client.choose("preset", 0);
    assert!(client.has(dialogs::QUESTION), "the points of this one were changed");
    let request = WheelRequest::Apply { slices: points(&[(15, 50)]), vessels: [None; VESSELS] };
    assert_eq!(client.choose("answer", "yes"), [Order::Wheel(Box::new(request))]);
    assert_eq!(client.text("foot.preset"), "Default-Preset");
    client.choose("preset", 1);
    assert_eq!(client.text("points.text"), "150 / 200");
    client.choose("act", "delete");
    client.choose("answer", "yes");
    assert_eq!(client.text("foot.preset"), "Default-Preset");
}

#[test]
fn the_presets_are_there_when_the_character_comes_back() {
    let folder = std::env::temp_dir().join(format!("kinetix-wheel-{}", std::process::id()));
    let kept = || Some(Kept::open(Some(folder.clone())));
    let mut client = Client::keeping(kept());
    client.open();
    client.choose("act", "new");
    client.stage.change("wheel-preset.name", "Team".into());
    client.choose("agreed", true);
    drop(client);
    let mut client = Client::keeping(kept());
    client.open();
    assert_eq!(client.text("foot.preset"), "Default-Preset", "the one that the server has");
    let Value::List(all) = client.stage.value("wheel.foot.presets") else { panic!() };
    assert_eq!(all.len(), 2);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_code_is_read() {
    let mut client = Client::opened();
    let code = client.destiny.code().unwrap();
    client.choose("act", "export");
    assert!(client.has(dialogs::QUESTION));
    client.choose("answer", "cancel");
    client.choose("act", "import");
    client.stage.change("wheel-preset.name", "From a friend".into());
    client.step();
    assert_eq!(client.stage.text("wheel-preset.problem"), "bad-code");
    client.stage.change("wheel-preset.code", "nonsense".into());
    client.choose("agreed", true);
    assert!(client.has(dialogs::NAMING));
    client.stage.change("wheel-preset.code", code::write(1, &points(&[]), &Default::default()).unwrap().into());
    client.step();
    assert_eq!(client.stage.text("wheel-preset.problem"), "bad-vocation");
    client.stage.change("wheel-preset.code", code.into());
    client.choose("agreed", true);
    assert!(!client.has(dialogs::NAMING));
    assert_eq!(client.text("points.text"), "75 / 200");
    assert!(!client.stage.is_true("wheel.foot.is-dirty"), "also the gem was found");
}

#[test]
fn the_wheel_of_another_is_only_seen() {
    let mut client = Client::new();
    client.tell(9, Some(wheel()));
    assert!(!client.has(WINDOW), "nobody asked for it");
    assert_eq!(client.choose("of", 9), [Order::Wheel(Box::new(WheelRequest::Ask(9)))]);
    client.tell(9, Some(wheel()));
    assert!(client.has(WINDOW));
    assert_eq!(client.text("head.title"), "Someone's Wheel of Destiny");
    client.choose("turn", 8);
    assert_eq!(client.text("points.text"), "75 / 200");
    for act in ["apply", "reset", "new", "delete"] {
        assert_eq!(client.choose("act", act), []);
    }
    assert!(!client.has(dialogs::NAMING) && !client.stage.is_true("wheel.foot.preset"));
}

#[test]
fn who_has_no_wheel_may_see_an_empty_one() {
    let mut client = Client::new();
    client.stage.open_window(WINDOW);
    client.step();
    client.tell(OWN, None);
    assert!(!client.has(WINDOW) && client.has(dialogs::QUESTION));
    client.choose("answer", "preview");
    assert!(client.has(WINDOW));
    assert_eq!(client.text("head.title"), "Wheel of Destiny - Preview");
    client.choose("turn", 14);
    assert_eq!(client.choose("act", "apply"), []);
    client.choose("act", "close");
    assert!(!client.has(WINDOW));
}

#[test]
fn what_it_gives_is_added_up() {
    let client = Client::opened();
    // 50 of capacity and 75 of mana, for a sorcerer.
    let lines = |path: &str| {
        let Value::List(all) = client.stage.value(&format!("wheel.summary.{path}")) else { panic!("{path}") };
        let text = |line: &Value, name: &str| match line {
            Value::Map(parts) => match parts.get(name) {
                Some(Value::Text(text)) => text.clone(),
                _ => String::new(),
            },
            _ => String::new(),
        };
        all.iter().map(|line| format!("{} {}", text(line, "text"), text(line, "value"))).collect::<Vec<_>>()
    };
    assert_eq!(lines("small"), ["Hit Points +0", "Mana +450", "Capacity +100", "Mitigation Mult. 0.00%"]);
    assert_eq!(lines("large").len(), 5);
    assert!(lines("medium").contains(&"Magic Skill Boost +1".to_owned()), "{:?}", lines("medium"));
    assert_eq!(lines("vessels")[0], "Damage and Healing +1");
    assert!(lines("all").len() > 8);
}
