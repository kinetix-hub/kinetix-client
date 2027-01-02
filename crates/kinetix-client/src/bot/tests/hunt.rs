// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_bot::Step;
use kinetix_core::Way;
use kinetix_protocol::{Item, LootPlaces, Thing, Tile};

use super::*;

const GRASS: u16 = 1;
pub const CORPSE: u16 = 2;
const LADDER: u16 = 3;
pub const MINOTAUR: u16 = 4011;
const ROPE: u16 = 4;
pub const HOME: Position = Position { x: 100, y: 100, z: 7 };

/// The second one is a corpse. The others are nothing special.
pub fn files() -> Appearances {
    let object = |id: u16, flags: &[u8]| {
        let inside =
            [&[8, id as u8 | 0x80, (id >> 7) as u8][..], &[0x12, 4, 0x1A, 2, 40, 1], &[0x1A, flags.len() as u8], flags]
                .concat();
        [vec![0x0A, inside.len() as u8], inside].concat()
    };
    let corpse = [&[42 << 3 & 0x7F | 0x80, (42 << 3 >> 7) as u8, 1][..]].concat();
    Appearances::read(
        &[
            object(GRASS, &[]),
            object(CORPSE, &corpse),
            object(LADDER, &[]),
            object(ROPE, &[]),
            object(MINOTAUR, &corpse),
        ]
        .concat(),
    )
    .unwrap()
}

pub fn item(id: u16, has_loot: bool) -> Thing {
    Thing::Item(Item { id, has_loot, ..Item::default() })
}

pub fn at(x: i32, y: i32) -> Position {
    HOME.moved(x, y, 0).unwrap()
}

impl Playing {
    pub fn walking(kept: Option<Kept>, language: &str) -> Self {
        let mut new = Self::new(kept, language);
        new.files = files();
        new.arrive(HOME, Vec::new());
        new.stage.open_window(WINDOW);
        new.stage.change(PAGE, "hunt".into());
        new.step();
        new
    }

    fn arrive(&mut self, center: Position, tiles: Vec<Tile>) {
        self.hear(Message::Map { center, tiles });
    }

    fn press(&mut self, what: &str) -> Vec<Order> {
        self.stage.change("bot-route.asked", what.into());
        self.step()
    }

    /// Walks there with the keys, one tile after the other.
    fn walk(&mut self, ways: &[Way]) {
        for way in ways {
            let (x, y) = way.offset();
            self.by_hand.push(Order::Step(*way));
            self.step();
            let own = self.state.map().center().unwrap();
            self.arrive(own.moved(x, y, 0).unwrap(), Vec::new());
            self.now += Duration::from_millis(200);
            self.step();
        }
    }

    fn create(&mut self, name: &str) {
        self.stage.change("bot-route.name", name.into());
        self.press("new");
        assert_eq!(self.stage.value("bot-route.problem"), Value::Nil);
        self.step();
        assert_eq!(self.stage.text("layout.bot.hunt.route"), name);
    }
}

#[test]
fn a_route_is_recorded_kept_and_walked() {
    let folder = std::env::temp_dir().join(format!("kinetix-hunt-{}", std::process::id()));
    let kept = || Some(Kept::open(Some(folder.clone())));
    let mut playing = Playing::walking(kept(), "pt");
    playing.press("record");
    assert!(playing.texts().contains("Escolha ou crie uma rota primeiro."));
    playing.create("Ratos");
    playing.click("#bot .record", 0);
    assert!(playing.texts().contains("Gravando: passo 1."));
    playing.walk(&[Way::East; 9]);
    let ladder = Target { spot: Spot::Tile { at: at(9, 1), index: 0 }, id: LADDER };
    // A corpse that is opened on the way does not count.
    let corpse = Target { spot: Spot::Tile { at: at(9, 0), index: 0 }, id: CORPSE };
    playing.by_hand = vec![Order::Use { what: corpse, window: 0 }, Order::Use { what: ladder, window: 0 }];
    playing.step();
    playing.arrive(Position { x: 109, y: 102, z: 6 }, Vec::new());
    playing.step();
    playing.click("#bot .record", 0);
    assert!(!playing.runner.hunting.is_recording());
    let written = "Ir para 100, 100, 7|Ir para 108, 100, 7|Ir para 109, 100, 7|em 109, 101, 7|Ir para 109, 102, 6";
    for step in written.split('|') {
        assert!(playing.texts().contains(step), "{step}\n{}", playing.texts());
    }
    // The next character walks the same route.
    let mut again = Playing::walking(kept(), "en");
    again.agree();
    again.stage.change("layout.bot.hunt.route", "Ratos".into());
    again.step();
    again.stage.change("layout.bot.hunt.on", true.into());
    let first = again.step();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(first, [Order::Path(vec![Way::East; 8])]);
    assert!(again.texts().contains("Going to step 2 of 5."));
    assert!(again.is_open(STATUS));
    // The player takes the character, and it goes on three seconds later.
    again.by_hand = vec![Order::Step(Way::South)];
    assert_eq!(again.step(), []);
    assert!(again.texts().contains("Paused: you are in control."));
    again.now += Duration::from_millis(3_100);
    assert_eq!(again.step(), [Order::Path(vec![Way::East; 8])]);
    // Off, it stops where it is.
    Runner::toggle(&mut again.stage);
    assert_eq!(again.step(), [Order::StopWalking]);
}

#[test]
fn it_takes_the_loot_and_uses_what_the_steps_say() {
    let mut playing = Playing::walking(None, "en");
    playing.agree();
    playing.create("Any");
    playing.runner.hunting.write_for_test(vec![
        Step::Walk(HOME),
        Step::UseWith { at: at(1, 0), item: ROPE },
        Step::Use { at: at(1, 0), item: LADDER },
    ]);
    playing.hear(Message::Belongings(vec![Carried { id: ROPE, tier: 0, amount: 1 }]));
    let tiles = |has_loot: bool| {
        vec![
            Tile { at: at(1, 0), things: vec![item(GRASS, false), item(LADDER, false)] },
            Tile { at: at(3, 0), things: vec![item(GRASS, false), item(CORPSE, false)] },
            Tile { at: at(2, 0), things: vec![item(GRASS, false), item(CORPSE, has_loot)] },
        ]
    };
    playing.arrive(HOME, tiles(true));
    playing.stage.change("layout.bot.hunt.repeats", false.into());
    playing.stage.change("layout.bot.hunt.on", true.into());
    playing.hear(Message::LootPlaces(LootPlaces { uses_main: true, places: Vec::new() }));
    let corpse = Target { spot: Spot::Tile { at: at(2, 0), index: 1 }, id: CORPSE };
    assert_eq!(playing.step(), [Order::Loot { what: corpse, with_others: true }]);
    playing.arrive(HOME, tiles(false));
    playing.now += Duration::from_millis(100);
    let used = playing.step();
    assert!(matches!(used[..], [Order::UseWith(Target { id: ROPE, .. }, _)]), "{used:?}");
    // It carries on, and warns when it ends.
    let mut orders = Vec::new();
    for _ in 0..10 {
        playing.now += Duration::from_millis(500);
        orders.extend(playing.step());
    }
    assert!(matches!(orders[..], [Order::Use { what: Target { id: LADDER, .. }, .. }]), "{orders:?}");
    assert!(playing.runner.take_warning() && !playing.runner.take_warning());
    assert!(!playing.stage.is_true("layout.bot.hunt.on"));
    assert!(playing.texts().contains("Stopped: the route is over."));
}

#[test]
fn it_leaves_the_loot_while_there_is_nowhere_to_put_it() {
    let mut playing = Playing::walking(None, "en");
    playing.agree();
    playing.create("Any");
    playing.runner.hunting.write_for_test(vec![Step::Walk(HOME), Step::Wait(60)]);
    playing.arrive(HOME, vec![Tile { at: at(2, 0), things: vec![item(GRASS, false), item(CORPSE, true)] }]);
    playing.stage.change("layout.bot.hunt.on", true.into());
    assert_eq!(playing.step(), []);
    playing.step();
    assert!(playing.texts().contains("Choose where to put it."), "{}", playing.texts());
    playing.hear(Message::LootPlaces(LootPlaces { uses_main: true, places: Vec::new() }));
    playing.now += Duration::from_millis(300);
    assert!(matches!(playing.step()[..], [Order::Loot { .. }]));
    assert!(!playing.texts().contains("Choose where"));
}

#[test]
fn the_steps_are_changed_by_hand() {
    let mut playing = Playing::walking(None, "en");
    playing.create("Any");
    let add = |playing: &mut Playing, kind: &str, text: &str| {
        playing.stage.change("bot-route.kind", kind.into());
        playing.stage.change("bot-route.text", text.into());
        playing.press("add");
        playing.stage.text("bot-route.problem")
    };
    assert_eq!(add(&mut playing, "walk", ""), "");
    assert_eq!(add(&mut playing, "wait", "5"), "");
    assert_eq!(add(&mut playing, "wait", "601"), "bad-wait");
    assert_eq!(add(&mut playing, "label", " "), "bad-label");
    assert_eq!(add(&mut playing, "say", " "), "bad-text");
    assert_eq!(add(&mut playing, "label", "a"), "");
    let steps = |playing: &Playing| playing.runner.hunting.steps_for_test().to_vec();
    let (walk, wait, label) = (Step::Walk(HOME), Step::Wait(5), Step::Label("a".into()));
    assert_eq!(steps(&playing), [walk.clone(), wait.clone(), label.clone()]);
    playing.press("up");
    playing.press("up");
    playing.press("up");
    assert_eq!(steps(&playing), [label, walk.clone(), wait.clone()]);
    playing.press("erase");
    playing.press("down");
    assert_eq!(steps(&playing), [wait, walk]);
    playing.press("ask");
    playing.click("#forget", 0);
    playing.step();
    assert!(!playing.is_open(hunting::QUESTION) && steps(&playing).is_empty());
    assert_eq!(playing.stage.value("bot.hunt.names"), Value::Nil);
}
