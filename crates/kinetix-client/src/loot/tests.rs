// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use std::path::PathBuf;

use kinetix_protocol::{LootPlace, Message, Standing};

use super::*;
use crate::arguments::Arguments;
use crate::hands::Picked;
use crate::settings::Kept;
use crate::stage::Asker;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
const BAG: u16 = 1;
const SWORD: u16 = 2;
const SPEAR: u16 = 3;
const WALL: u16 = 4;

/// The number, the flags as `field, 1`, and the name.
fn files() -> Appearances {
    let object = |id: u16, flags: &[u8], name: &str| {
        let flags: Vec<u8> = flags.iter().flat_map(|&field| [field << 3, 1]).chain([0x90, 1, 1]).collect();
        let flags = if id == WALL { vec![] } else { flags };
        let picture = [0x12, 4, 0x1A, 2, 40, 1];
        let name = [&[0x22, name.len() as u8], name.as_bytes()].concat();
        let inside = [&[8, id as u8][..], &picture, &[0x1A, flags.len() as u8], &flags, &name].concat();
        [vec![0x0A, inside.len() as u8], inside].concat()
    };
    let all = [object(BAG, &[5], "bag"), object(SWORD, &[], "sword"), object(SPEAR, &[], "spear")];
    Appearances::read(&[all.concat(), object(WALL, &[], "wall")].concat()).unwrap()
}

struct Looter {
    stage: Stage,
    state: State,
    files: Appearances,
    hands: Hands,
    loot: Loot,
    layouts: Layouts,
}

impl Looter {
    fn new(kept: Option<Kept>) -> Self {
        let given = ["--root", PROJECT, "--language", "en"].map(str::to_owned);
        let mut stage = Stage::open(&Arguments::read(given.into_iter()).unwrap()).unwrap();
        stage.set_view(1366, 768, 1.0);
        for window in ["skills", "options"] {
            stage.close(window);
        }
        let mut layouts = Layouts::new(kept);
        layouts.enter("Ana", &mut stage);
        let mut new = Self {
            stage,
            state: State::default(),
            files: files(),
            hands: Hands::default(),
            loot: Loot::default(),
            layouts,
        };
        new.loot.open(&mut new.stage, &new.layouts);
        new
    }

    /// What the server is told, and why something was not done.
    fn step(&mut self) -> (Vec<Order>, Option<&'static str>) {
        self.stage.update();
        for request in std::mem::take(&mut self.stage.requests) {
            if let kinetix_script::Command::Game(kinetix_script::GameCommand::Loot(step)) = request {
                self.loot.obey(step, &mut self.hands, &mut self.stage, &self.layouts);
            }
        }
        let (hands, stage) = (&mut self.hands, &mut self.stage);
        let told = self.loot.update(&self.state, &self.files, hands, stage, &self.layouts);
        self.stage.update();
        self.stage.paint(|_| {});
        told
    }

    fn orders(&mut self) -> Vec<Order> {
        self.step().0
    }

    fn click(&mut self, selector: &str, place: usize) -> Vec<Order> {
        let area = *self.stage.interface.areas(selector, 100).get(place).unwrap_or_else(|| panic!("{selector}"));
        self.stage.interface.pointer_moved(area.x + 3.0, area.y + 3.0);
        self.stage.interface.pointer_pressed();
        self.stage.interface.pointer_released();
        self.orders()
    }

    /// The player points at it, wherever it is.
    fn point(&mut self, spot: Spot, id: u16) -> Vec<Order> {
        assert!(self.hands.is_choosing(Asker::Loot) && !self.stage.interface.is_open(WINDOW));
        self.hands.let_go(&mut self.stage);
        self.hands.picked = Some(Picked { asker: Asker::Loot, target: Target { spot, id }, tier: 0 });
        let orders = self.orders();
        assert!(self.stage.interface.is_open(WINDOW));
        orders
    }

    fn told(&mut self, uses_main: bool, places: Vec<LootPlace>) {
        self.state.apply(&Message::LootPlaces(LootPlaces { uses_main, places }), &|_| false).unwrap();
    }

    fn texts(&self) -> Vec<String> {
        self.stage.interface.texts().map(|text| text.to_string()).collect()
    }
}

const LINES: &str = "#manage-containers .places .line";

#[test]
fn each_kind_of_loot_has_its_containers() {
    let mut player = Looter::new(None);
    assert_eq!(player.orders(), [Order::LootList { accepts: false, things: vec![] }], "said when the game begins");
    player.told(true, vec![LootPlace { kind: 30, loot: BAG, obtain: 0 }]);
    player.stage.open_window(WINDOW);
    assert_eq!((player.orders(), player.orders()), (vec![], vec![]));
    let locked = |player: &Looter| player.stage.interface.areas("#manage-containers .premium", 100).len();
    assert!(player.stage.is_true("loot.uses-main") && player.texts().contains(&"Weapons: Fist".into()));
    assert!(player.stage.interface.areas(LINES, 100).len() == 26 && locked(&player) == 50, "all but the first");
    player.state.apply(&Message::Standing(Standing { has_premium: true, ..Standing::default() }), &|_| false).unwrap();
    player.orders();
    assert_eq!(locked(&player), 0);

    // The gold is the second one, and only has a container for the loot.
    let (loot, obtain) = (LootSide::Loot, LootSide::Obtain);
    assert_eq!(player.click("#open-loot", 1), [Order::OpenLootPlace { kind: 30, side: loot }]);
    assert_eq!(player.click("#open-obtain", 1), []);
    assert_eq!(player.click("#forget-obtain", 1), []);
    assert_eq!(player.click("#forget-loot", 1), [Order::KeepLootIn { kind: 30, side: loot, container: None }]);
    assert_eq!(player.click("#choose-obtain", 0), []);
    let bag = Target { spot: Spot::Worn(3), id: BAG };
    assert_eq!(player.point(Spot::Worn(3), BAG), [Order::KeepLootIn { kind: 31, side: obtain, container: Some(bag) }]);
    let on_map = Spot::Tile { at: kinetix_core::Position { x: 1, y: 1, z: 7 }, index: 1 };
    for (spot, id) in [(on_map, BAG), (Spot::Worn(6), SWORD)] {
        player.click("#choose-loot", 0);
        assert_eq!(player.point(spot, id), []);
        assert!(player.stage.interface.is_open(NOTICE));
        player.click("#loot-notice #ok", 0);
        assert!(!player.stage.interface.is_open(NOTICE));
    }
}

#[test]
fn the_main_container_is_only_told_once() {
    let mut player = Looter::new(None);
    player.told(false, vec![]);
    player.stage.open_window(WINDOW);
    player.orders();
    assert_eq!(player.click("#uses-main checkbox", 0), [Order::KeepLootInMain(true)]);
    assert_eq!(player.orders(), []);
    // The server says nothing, and the window still knows it when it opens again.
    player.click("#close", 0);
    assert!(!player.stage.interface.is_open(WINDOW));
    player.orders();
    player.stage.open_window(WINDOW);
    assert_eq!(player.orders(), []);
    assert!(player.stage.is_true("loot.uses-main"));
}

#[test]
fn the_lists_say_what_is_left_and_are_kept() {
    let folder: PathBuf = std::env::temp_dir().join(format!("kinetix-loot-{}", std::process::id()));
    let kept = || Some(Kept::open(Some(folder.clone())));
    let mut player = Looter::new(kept());
    player.stage.open_window(WINDOW);
    player.orders();
    let list = |accepts, things: &[u16]| vec![Order::LootList { accepts, things: things.to_vec() }];
    player.click("#add", 0);
    assert_eq!(player.point(Spot::Worn(6), SWORD), list(false, &[SWORD]));
    player.click("#add", 0);
    assert_eq!(player.point(Spot::Worn(6), WALL), [], "nobody carries a wall");
    player.hands.to_list = Some(SPEAR);
    assert_eq!(player.orders(), list(false, &[SWORD, SPEAR]));
    assert_eq!(player.hands.listed.iter().copied().collect::<Vec<_>>(), [SWORD, SPEAR]);
    let names = |player: &Looter| {
        let texts = player.texts();
        ["spear", "sword"].into_iter().filter(|name| texts.contains(&(*name).into())).count()
    };
    assert_eq!(names(&player), 2);
    player.stage.change("loot.search", "SPE".into());
    player.orders();
    assert_eq!(names(&player), 1);
    assert_eq!(player.click("#remove", 0), list(false, &[SWORD]));
    assert_eq!(player.click("#accepted", 0), list(true, &[]), "it is another list");
    assert!(player.stage.text("loot.search").is_empty() && player.hands.listed.is_empty());

    // The next time, it is as it was.
    let mut again = Looter::new(kept());
    assert_eq!(again.orders(), list(true, &[]));
    again.stage.open_window(WINDOW);
    again.orders();
    assert_eq!(again.click("#skipped", 0), list(false, &[SWORD]));
    again.click("#clear", 0);
    again.click("#clear-loot-list #cancel", 0);
    assert_eq!(again.loot.list(), [SWORD]);
    again.click("#clear", 0);
    assert_eq!(again.click("#clear-loot-list #ok", 0), list(false, &[]));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_list_has_an_end_and_the_window_shows_a_part() {
    let mut player = Looter::new(None);
    player.loot.lists[0] = (1000..1000 + MOST_IN_LOOT_LIST as u16).collect();
    player.stage.open_window(WINDOW);
    player.orders();
    assert_eq!(player.stage.interface.areas("#manage-containers .list .line", 1000).len(), MOST_SHOWN);
    assert_eq!(player.stage.number("loot.hidden"), Some((MOST_IN_LOOT_LIST - MOST_SHOWN) as f64));
    player.hands.to_list = Some(SWORD);
    assert_eq!(player.step(), (vec![], Some(FULL)));
}
