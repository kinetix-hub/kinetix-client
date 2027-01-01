// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

use super::super::drops::Drops;
use super::*;

const SEEN: &str = "analysers.drops";
const PAGE: &str = "cyclopedia.items.number";
const FOLLOWS: &str = "cyclopedia-choice.items.is-followed";

struct Waiting {
    hunting: Hunting,
    drops: Drops,
}

impl Waiting {
    fn new(kept: Option<Kept>) -> Self {
        let hunting = Hunting::new(kept, &["drop-tracker"]);
        let drops = Drops::open(&hunting.layouts);
        Self { hunting, drops }
    }

    fn step(&mut self, now: i64) {
        self.hunting.stage.update();
        self.drops.update(now, &mut self.hunting.stage, &self.hunting.layouts);
        self.hunting.stage.update();
        self.hunting.stage.paint(|_| {});
        assert_eq!(self.hunting.stage.problem(), None);
    }

    /// The same as the box in the page of the thing.
    fn follow(&mut self, item: u16, now: i64) {
        self.hunting.stage.change(PAGE, u32::from(item).into());
        self.step(now);
        let was = self.hunting.stage.is_true(FOLLOWS);
        self.hunting.stage.change(FOLLOWS, (!was).into());
        self.step(now);
        self.hunting.stage.change(PAGE, Value::Nil);
        self.step(now);
    }

    fn kill(&mut self, left: &[(u16, u8)], now: i64, has_premium: bool) -> Option<String> {
        let left: Vec<_> = left.iter().map(|&(id, amount)| Item { id, amount, ..Item::default() }).collect();
        let (stage, layouts) = (&self.hunting.stage, &self.hunting.layouts);
        let told = self.drops.hear(("rat", &Outfit::default(), &left), now, has_premium, stage, layouts);
        self.step(now);
        told
    }

    fn rows(&self) -> Vec<(f64, usize)> {
        let Value::List(rows) = self.hunting.stage.value(SEEN) else { panic!() };
        let row = |row: &Value| {
            let Value::List(drops) = row.get("drops").unwrap() else { panic!() };
            (row.get("count").and_then(Value::number).unwrap(), drops.len())
        };
        rows.iter().map(row).collect()
    }
}

#[test]
fn what_the_player_chose_is_counted_and_stays() {
    let mut waiting = Waiting::new(None);
    assert_eq!(waiting.kill(&[(COIN, 5)], 10, true), None);
    waiting.follow(COIN, 10);
    assert_eq!(waiting.rows(), [(0.0, 0)]);
    let told = waiting.kill(&[(COIN, 5), (VIAL, 7)], 20, false).unwrap();
    assert_eq!(told, "Valuable loot: {1|coin} dropped by rat!");
    waiting.kill(&[(COIN, 2)], 40, false).unwrap();
    assert_eq!(waiting.rows(), [(7.0, 2)]);
    let texts = waiting.hunting.texts();
    assert!(texts.contains("Loot Drops: 7") && texts.contains("rat (5)"), "{texts}");
    waiting.step(65);
    assert_eq!(waiting.rows(), [(7.0, 2)]);
    waiting.step(66);
    assert_eq!(waiting.rows(), [(7.0, 1)]);
    waiting.step(10_000);
    assert_eq!(waiting.rows(), [(7.0, 0)]);
    waiting.follow(COIN, 10_000);
    assert!(waiting.rows().is_empty());
}

#[test]
fn what_is_worth_a_lot_comes_by_itself_and_goes_away() {
    let mut waiting = Waiting::new(None);
    waiting.hunting.stage.change("layout.analysers.drops.least", 8.0.into());
    assert_eq!(waiting.kill(&[(COIN, 1)], 10, false), None);
    assert!(waiting.kill(&[(COIN, 1)], 10, true).is_some());
    waiting.step(130);
    assert_eq!(waiting.rows(), [(1.0, 0)]);
    waiting.step(131);
    assert!(waiting.rows().is_empty());
    // It is only followed when it is worth more than that.
    waiting.hunting.stage.change("layout.analysers.drops.least", 9.0.into());
    assert_eq!(waiting.kill(&[(COIN, 1)], 140, true), None);
}

#[test]
fn the_menu_takes_one_away_or_all() {
    let mut waiting = Waiting::new(None);
    waiting.follow(COIN, 10);
    waiting.follow(VIAL, 10);
    for entry in 0..2 {
        let stage = &mut waiting.hunting.stage;
        let area = stage.interface.area("#drop-tracker .thing").unwrap();
        stage.interface.pointer_moved(area.x + 60.0, area.y + 5.0);
        stage.interface.pointer_pressed_right();
        stage.interface.pointer_released_right();
        stage.update();
        stage.update();
        let area = stage.interface.areas("#context-menu .entry", 2)[entry];
        stage.interface.pointer_moved(area.x + 20.0, area.y + area.height / 2.0);
        stage.interface.pointer_pressed();
        stage.interface.pointer_released();
        waiting.step(11);
        if entry == 0 {
            assert_eq!(waiting.rows().len(), 1);
            waiting.follow(COIN, 12);
            assert_eq!(waiting.rows().len(), 2);
        }
    }
    assert!(waiting.rows().is_empty());
}

#[test]
fn a_character_finds_again_what_it_follows() {
    let folder = std::env::temp_dir().join(format!("kinetix-drops-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let kept = Kept::open(Some(folder.clone()));
    let mut waiting = Waiting::new(Some(kept.clone()));
    waiting.follow(COIN, 10);
    waiting.kill(&[(COIN, 3)], 20, false);
    let mut again = Waiting::new(Some(kept));
    again.step(500);
    assert_eq!(again.rows(), [(3.0, 0)]);
    std::fs::remove_dir_all(&folder).unwrap();
}
