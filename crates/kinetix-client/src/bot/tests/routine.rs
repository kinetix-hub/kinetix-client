// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use kinetix_bot::{DUMMIES, Deal, Step};
use kinetix_protocol::{Container, Item, Kind, Thing, Tile};

use super::combat::someone;
use super::hunt::{CORPSE, HOME, MINOTAUR, at, files, item};
use super::*;

const CHEESE: u16 = 3607;
const COIN: u16 = 3031;
const ROD: u16 = 28_556;
const KNIFE: u16 = 5908;

fn playing(things: &[u16]) -> Playing {
    let mut new = Playing::new(None, "en");
    new.agree();
    let carried = things.iter().map(|id| Carried { id: *id, tier: 0, amount: 1 });
    new.hear(Message::Belongings(carried.collect()));
    new
}

fn carried(id: u16) -> Target {
    Target { spot: ANYWHERE, id }
}

fn on(id: u16) -> Target {
    Target { spot: Spot::Tile { at: at(1, 0), index: 1 }, id }
}

impl Playing {
    fn turn(&mut self, row: &str) {
        self.stage.change(&format!("layout.bot.{row}.on"), true.into());
    }

    fn beside(&mut self, things: Vec<Thing>) {
        self.hear(Message::Map { center: HOME, tiles: vec![Tile { at: at(1, 0), things }] });
    }
}

#[test]
fn it_eats_when_the_food_that_was_told_is_over() {
    let mut playing = playing(&[CHEESE]);
    let player = Player { health: 200, most_health: 200, food: 90, level: 30, ..Player::default() };
    playing.runner.hear(&Message::Player(player));
    playing.hear(Message::Player(player));
    playing.turn("food");
    assert_eq!(playing.step(), []);
    playing.now += Duration::from_secs(29);
    assert_eq!(playing.step(), []);
    playing.now += Duration::from_secs(2);
    assert_eq!(playing.step(), [Order::Use { what: carried(CHEESE), window: 0 }]);
}

#[test]
fn it_exercises_and_hears_when_the_server_ends_it() {
    let mut playing = playing(&[ROD]);
    playing.beside(vec![item(1, false), item(DUMMIES[0], false)]);
    playing.turn("exercise");
    playing.stage.change("layout.bot.exercise.choice", u32::from(ROD).into());
    playing.stage.open_window(WINDOW);
    playing.stage.change(PAGE, "routine".into());
    playing.step();
    playing.step();
    assert!(playing.texts().contains("Only in a protection zone."), "{}", playing.texts());
    playing.hear(Message::Conditions { marks: PROTECTED, taint: 0 });
    let begins = Order::UseWith(carried(ROD), on(DUMMIES[0]));
    assert_eq!(playing.step(), std::slice::from_ref(&begins));
    let says = |playing: &mut Playing, text: &str| {
        playing.runner.hear(&Message::Text { mode: 30, channel: None, text: text.into() });
    };
    says(&mut playing, "You have started training on an exercise dummy.");
    playing.now += Duration::from_secs(60);
    assert_eq!(playing.step(), []);
    says(&mut playing, "Your training weapon has disappeared.");
    assert_eq!(playing.step(), [begins]);
}

#[test]
fn it_changes_the_coins_of_a_bag_and_not_of_a_trade() {
    let mut playing = playing(&[COIN]);
    let pile = |id, amount| Item { id, amount, ..Item::default() };
    let bag =
        Container { window: 3, can_change: true, items: vec![pile(COIN, 99), pile(COIN, 100)], ..Container::default() };
    playing.hear(Message::Container(bag.into()));
    playing.turn("coins");
    playing.runner.hear(&Message::TradeOffer { is_theirs: false, name: "Ana".into(), items: Vec::new() });
    assert_eq!(playing.step(), []);
    playing.runner.hear(&Message::TradeClosed);
    let what = Target { spot: Spot::Inside { container: 3, slot: 1 }, id: COIN };
    assert_eq!(playing.step(), [Order::Use { what, window: 0 }]);
}

#[test]
fn the_knife_goes_on_the_corpse_without_loot_and_nobody_over_it() {
    let mut playing = playing(&[KNIFE]);
    playing.files = files();
    playing.turn("skin");
    let corpse = |has_loot| vec![item(MINOTAUR, has_loot)];
    let wait = |playing: &mut Playing| {
        playing.step();
        playing.now += Duration::from_secs(4);
        playing.step()
    };
    playing.beside([corpse(false), vec![someone(5, "Ana", Kind::Player(0))]].concat());
    assert_eq!(wait(&mut playing), []);
    playing.beside(vec![item(CORPSE, false)]);
    assert_eq!(wait(&mut playing), [], "nothing comes out of this one");
    playing.beside(corpse(false));
    let corpse = Target { spot: Spot::Tile { at: at(1, 0), index: 0 }, id: MINOTAUR };
    assert_eq!(wait(&mut playing), [Order::UseWith(carried(KNIFE), corpse)]);
}

#[test]
fn it_goes_on_after_the_connection_fell_only_if_it_was_asked_to() {
    let mut playing = playing(&[]);
    playing.runner.stop("lost", &mut playing.stage);
    playing.runner.go_on(&mut playing.stage);
    assert!(!playing.stage.is_true(ON));
    playing.turn("return");
    playing.step();
    playing.runner.go_on(&mut playing.stage);
    assert!(playing.stage.is_true(ON));
}

#[test]
fn a_route_of_another_client_becomes_one_of_these() {
    let folder = std::env::temp_dir().join(format!("kinetix-bring-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("routes/import")).unwrap();
    let old = "goto:100,100,7\ngoto:105,100,7\nfunction:return true\ngoto:105,101,8\nnpcsay:hi\n";
    std::fs::write(folder.join("routes/import/Old_rats.cfg"), old).unwrap();
    let mut playing = Playing::walking(Some(Kept::open(Some(folder.clone()))), "en");
    playing.click("#bot .import", 0);
    assert!(playing.is_open("bot-import"));
    playing.step();
    assert!(playing.texts().contains("Old_rats"));
    playing.click("#bot-import table-row", 0);
    playing.click("#bring", 0);
    playing.step();
    std::fs::remove_dir_all(&folder).unwrap();
    let texts = playing.texts();
    for text in ["\"Old rats\" was created with 4 steps", "1 of them", "function (1)"] {
        assert!(texts.contains(text), "{text}\n{texts}");
    }
    assert_eq!(playing.stage.text("layout.bot.hunt.route"), "Old rats");
    let steps = playing.runner.hunting.steps_for_test();
    assert_eq!(steps.len(), 4);
    assert!(matches!(&steps[3], Step::Talk { npc, deal: Deal::Say(text), .. } if npc.is_empty() && text == "hi"));
    playing.stage.interface.key(kinetix_ui::Key::Escape, false);
    playing.step();
    assert!(!playing.is_open("bot-import"));
}
