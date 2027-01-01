// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Cyclopedia: one window with a page for each thing that the character learns about the world.

mod beast_page;
mod bestiary;
mod charm_kinds;
mod charm_slots;
mod charms;
mod tracker;

use kinetix_protocol::{BeastNews, BeastRequest, Message, Order};
use kinetix_ui::Value;

use crate::game::Game;
use crate::layouts::Layouts;
use crate::stage::Stage;
use bestiary::Bestiary;
use charms::{Around, Charms, QUESTION};
use tracker::Tracker;

const WINDOW: &str = "cyclopedia";
const DATA: &str = "cyclopedia";
/// What the player does in the windows.
const CHOICE: &str = "cyclopedia-choice";
/// The pages, in the order of the official client.
const TABS: [&str; 2] = ["bestiary", "charms"];
/// How the server numbers the charm points and the echoes: what is left, and then all of them.
const POINTS: [(&str, u8); 4] = [("points", 0x1E), ("echoes", 0x1F), ("all-points", 0x20), ("all-echoes", 0x21)];
/// What the character has with it and in the bank.
const GOLD: [u8; 2] = [0, 1];

/// What the character can pay with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Purse {
    gold: u64,
    points: u64,
    echoes: u64,
}

#[derive(Default)]
pub struct Cyclopedia {
    bestiary: Bestiary,
    charms: Charms,
    tracker: Tracker,
    is_open: bool,
}

impl Cyclopedia {
    pub fn hear(&mut self, message: &Message) {
        if let Message::Beasts(news) = message {
            self.tracker.hear(news);
            self.bestiary.hear(news);
            if let BeastNews::Charms(book) = &**news {
                self.charms.hear(book);
            }
        }
    }

    /// Reads what this character chose.
    pub fn open(&mut self, layouts: &Layouts) {
        self.tracker.open(layouts);
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        stage.close(QUESTION);
        for path in [DATA, CHOICE, QUESTION] {
            stage.change(path, Value::Nil);
        }
        self.tracker.close(stage);
        *self = Self::default();
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, game: &Game, stage: &mut Stage, layouts: &Layouts) -> Vec<Order> {
        let mut requests = Vec::new();
        let shown = taken(stage, "beast");
        if shown.is_some() {
            stage.change(&format!("{CHOICE}.tab"), "bestiary".into());
            stage.open_window(WINDOW);
        }
        let is_open = stage.interface.is_open(WINDOW);
        if is_open && !self.is_open {
            requests.push(BeastRequest::Open);
            self.bestiary.begin();
            put(
                stage,
                &format!("{DATA}.tabs"),
                Value::List(TABS.map(|name| Value::map([("name", name.into())])).into()),
            );
            if !TABS.contains(&stage.text(&format!("{CHOICE}.tab")).as_str()) {
                stage.change(&format!("{CHOICE}.tab"), "bestiary".into());
            }
        } else if self.is_open && !is_open {
            (self.bestiary, self.charms) = (Bestiary::default(), Charms::default());
            stage.close(QUESTION);
            for path in [DATA, CHOICE, QUESTION] {
                stage.change(path, Value::Nil);
            }
        }
        self.is_open = is_open;
        requests.extend(self.tracker.update(&game.races, stage, layouts));
        if is_open {
            requests.extend(shown.map(|race| self.bestiary.look_at(race)));
            let purse = show_purse(game, stage);
            requests.extend(self.bestiary.update(&game.races, &self.tracker, stage));
            let around = Around {
                races: &game.races,
                purse,
                has_premium: game.state.standing().has_premium,
                creature: self.bestiary.creature(),
            };
            requests.extend(self.charms.update(around, stage));
            let can_back = stage.text(&format!("{CHOICE}.tab")) == "bestiary" && self.bestiary.can_go_back();
            put(stage, &format!("{DATA}.can-back"), can_back.into());
        }
        requests.into_iter().map(Order::Beasts).collect()
    }
}

fn show_purse(game: &Game, stage: &mut Stage) -> Purse {
    let amount = |amount: u64| Value::Number(amount as f64);
    let gold = GOLD.into_iter().map(|kind| game.state.resource(kind)).fold(0, u64::saturating_add);
    let points = POINTS.map(|(name, kind)| (name, amount(game.state.resource(kind))));
    let purse = points.into_iter().chain([("gold", amount(gold))]);
    let purse = Value::Map(purse.map(|(name, amount)| (name.to_owned(), amount)).collect());
    put(stage, &format!("{DATA}.purse"), purse);
    let [points, echoes, ..] = POINTS.map(|(_, kind)| game.state.resource(kind));
    Purse { gold, points, echoes }
}

fn put(stage: &mut Stage, path: &str, value: Value) {
    if stage.value(path) != value {
        stage.change(path, value);
    }
}

/// Takes what a window asked for, so that it is done only once.
fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    let path = format!("{CHOICE}.{name}");
    let value = stage.value(&path);
    if value == Value::Nil {
        return None;
    }
    stage.change(&path, Value::Nil);
    Some(value)
}

fn taken(stage: &mut Stage, name: &str) -> Option<u16> {
    take(stage, name)?.number().map(|number| number as u16)
}

fn number(number: u16) -> Value {
    u32::from(number).into()
}

#[cfg(test)]
mod tests;
