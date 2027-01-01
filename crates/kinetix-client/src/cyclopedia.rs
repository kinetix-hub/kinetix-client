// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The Cyclopedia: one window with a page for each thing that the character learns about the world.

mod archive;
mod beast_page;
pub mod bestiary;
mod boss_slots;
mod boss_waits;
mod bosses;
mod character;
mod charm_kinds;
mod charm_slots;
mod charms;
mod difficulty;
mod houses;
pub mod items;
mod tracker;

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kinetix_protocol::{BeastNews, BeastRequest, BossNews, CloserWindow, Message, Order};
use kinetix_ui::Value;
use winit::keyboard::KeyCode;

use crate::game::Game;
use crate::layouts::Layouts;
use crate::stage::Stage;
use archive::Archive;
use bestiary::Bestiary;
use boss_slots::BossSlots;
use boss_waits::BossWaits;
use bosses::{Bosses, Rules};
use character::Character;
use charms::{Around, Charms, QUESTION};
use difficulty::BossDifficulty;
use houses::Houses;
use items::Items;
use tracker::Tracker;

const WINDOW: &str = "cyclopedia";
const DATA: &str = "cyclopedia";
/// What the player does in the windows.
const CHOICE: &str = "cyclopedia-choice";
/// The pages, in the order of the official client.
const TABS: [&str; 9] = [ITEMS, BESTIARY, "charms", MAP, HOUSES, CHARACTER, BOSSTIARY, BOSS_SLOTS, ARCHIVE];
const ITEMS: &str = "items";
const BESTIARY: &str = "bestiary";
const BOSSTIARY: &str = "bosstiary";
const BOSS_SLOTS: &str = "boss-slots";
const ARCHIVE: &str = "archive";
const CHARACTER: &str = "character";
/// Its page is of the small map, which knows what was seen of the world.
const MAP: &str = "map";
const HOUSES: &str = "houses";
/// How often the waits are counted while one of them is in sight.
const TICK: Duration = Duration::from_secs(1);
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

pub struct Cyclopedia {
    items: Items,
    /// The page where the item was chosen, which the player can go back to.
    came_from: Option<String>,
    bestiary: Bestiary,
    charms: Charms,
    tracker: Tracker,
    rules: Rules,
    bosses: Bosses,
    boss_slots: BossSlots,
    boss_tracker: Tracker,
    waits: BossWaits,
    difficulty: BossDifficulty,
    archive: Archive,
    character: Character,
    houses: Houses,
    tick_at: Option<Instant>,
    is_open: bool,
    tab: String,
    /// Something new is known of a boss, and the page in sight is no longer right.
    learned_boss: bool,
}

impl Default for Cyclopedia {
    fn default() -> Self {
        Self {
            items: Items::default(),
            came_from: None,
            bestiary: Bestiary::default(),
            charms: Charms::default(),
            tracker: Tracker::of_beasts(),
            rules: Rules::default(),
            bosses: Bosses::default(),
            boss_slots: BossSlots::default(),
            boss_tracker: Tracker::of_bosses(),
            waits: BossWaits::default(),
            difficulty: BossDifficulty::default(),
            archive: Archive::default(),
            character: Character::default(),
            houses: Houses::default(),
            tick_at: None,
            is_open: false,
            tab: String::new(),
            learned_boss: false,
        }
    }
}

impl Cyclopedia {
    /// The arrows go through the houses while the pointer is over their list. Returns whether the key was for it.
    pub fn key(code: KeyCode, stage: &mut Stage) -> bool {
        let steps = match code {
            KeyCode::ArrowUp => -1.0,
            KeyCode::ArrowDown => 1.0,
            _ => return false,
        };
        let is_pointed = stage.interface.is_open(WINDOW) && stage.interface.is_pointed("#cyclopedia .house-list");
        if is_pointed {
            let path = format!("{CHOICE}.houses.steps");
            let before = stage.number(&path).unwrap_or_default();
            stage.change(&path, (before + steps).into());
        }
        is_pointed
    }

    pub fn hear(&mut self, message: &Message) {
        self.archive.hear(message);
        self.character.hear(message);
        self.houses.hear(message);
        if let Message::Closer { window: CloserWindow::Cyclopedia, things } = message {
            self.items.hear(things);
        }
        if let Message::Beasts(news) = message {
            self.tracker.hear(news);
            self.boss_tracker.hear(news);
            self.bestiary.hear(news);
            match &**news {
                BeastNews::Charms(book) => self.charms.hear(book),
                BeastNews::Bosses(news) => self.hear_bosses(news),
                _ => {}
            }
        }
    }

    fn hear_bosses(&mut self, news: &BossNews) {
        match news {
            BossNews::Rules(rules) => {
                self.rules = *rules;
                self.bosses.refresh();
                self.boss_slots.refresh();
            }
            BossNews::All(all) => self.bosses.hear(all),
            BossNews::Places(places) => self.boss_slots.hear(places),
            BossNews::Learned(_) => self.learned_boss = true,
            BossNews::Waits(ends) => {
                self.waits.hear(ends);
            }
            BossNews::Difficulty(news) => self.difficulty.hear(news),
        }
    }

    /// Reads what this character chose.
    pub fn open(&mut self, layouts: &Layouts) {
        self.tracker.open(layouts);
        self.boss_tracker.open(layouts);
        self.waits.open(layouts);
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        stage.close(WINDOW);
        stage.close(QUESTION);
        for path in [DATA, CHOICE, QUESTION] {
            stage.change(path, Value::Nil);
        }
        self.tracker.close(stage);
        self.boss_tracker.close(stage);
        BossWaits::close(stage);
        self.difficulty.close(stage);
        self.houses.leave(stage);
        *self = Self::default();
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: Instant, game: &Game, stage: &mut Stage, layouts: &Layouts) -> Vec<Order> {
        let mut requests = Vec::new();
        let shown = taken(stage, "beast");
        if shown.is_some() {
            stage.change(&format!("{CHOICE}.tab"), BESTIARY.into());
            stage.open_window(WINDOW);
        }
        let boss = taken(stage, "boss");
        if boss.is_some() {
            stage.change(&format!("{CHOICE}.tab"), BOSSTIARY.into());
            stage.open_window(WINDOW);
        }
        let item = items::wanted(stage);
        if item.is_some() {
            let tab = stage.text(&format!("{CHOICE}.tab"));
            self.came_from = (self.is_open && tab != ITEMS).then_some(tab);
            stage.change(&format!("{CHOICE}.tab"), ITEMS.into());
            stage.open_window(WINDOW);
        }
        if take(stage, "map").is_some() {
            stage.change(&format!("{CHOICE}.tab"), MAP.into());
            stage.open_window(WINDOW);
        }
        let house = take(stage, "house").and_then(|house| house.number()).map(|house| house as u32);
        if house.is_some() {
            stage.change(&format!("{CHOICE}.tab"), HOUSES.into());
            stage.open_window(WINDOW);
        }
        let spell = taken(stage, "spell");
        if spell.is_some() {
            stage.change(&format!("{CHOICE}.tab"), ARCHIVE.into());
            stage.open_window(WINDOW);
        }
        let is_open = stage.interface.is_open(WINDOW);
        if is_open && !self.is_open {
            requests.push(BeastRequest::Open);
            self.bestiary.begin();
            Bosses::begin(stage);
            put(
                stage,
                &format!("{DATA}.tabs"),
                Value::List(TABS.map(|name| Value::map([("name", name.into())])).into()),
            );
            if !TABS.contains(&stage.text(&format!("{CHOICE}.tab")).as_str()) {
                stage.change(&format!("{CHOICE}.tab"), BESTIARY.into());
            }
        } else if self.is_open && !is_open {
            (self.bestiary, self.charms) = (Bestiary::default(), Charms::default());
            (self.bosses, self.boss_slots) = (Bosses::default(), BossSlots::default());
            self.items = Items::default();
            self.archive = Archive::default();
            self.character = Character::default();
            self.came_from = None;
            self.tab.clear();
            stage.close(QUESTION);
            for path in [DATA, CHOICE, QUESTION] {
                stage.change(path, Value::Nil);
            }
        }
        self.is_open = is_open;
        self.count(now, game, stage, layouts);
        requests.extend(self.difficulty.update(now, &game.races, stage));
        for tracker in [&mut self.tracker, &mut self.boss_tracker] {
            requests.extend(tracker.update(&game.races, &self.waits, stage, layouts));
        }
        let is_character = is_open && stage.text(&format!("{CHOICE}.tab")) == CHARACTER;
        let mut orders = self.character.update(is_character, game, stage);
        if is_open && stage.text(&format!("{CHOICE}.tab")) == HOUSES {
            let today = today().try_into().unwrap_or(u32::MAX);
            orders.extend(self.houses.update(now, today, house, game, stage));
        } else {
            self.houses.leave(stage);
        }
        self.archive.show_preview(is_open && stage.text(&format!("{CHOICE}.tab")) == ARCHIVE, stage);
        if is_open {
            if stage.text(&format!("{CHOICE}.tab")) == ARCHIVE {
                self.archive.update(now, spell, &game.state, stage);
            }
            if let Some(item) = item {
                self.items.look_at(item, &game.appearances, stage);
            }
            orders.extend(self.show_items(game, stage, layouts));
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
            if let Some(race) = boss {
                self.bosses.look_at(race, stage);
            }
            requests.extend(self.turn_to(stage.text(&format!("{CHOICE}.tab"))));
            requests.extend(self.bosses.update(&game.races, &self.rules, &self.boss_tracker, stage));
            requests.extend(self.boss_slots.update(&game.races, &self.rules, purse.gold, stage));
            let can_back = match self.tab.as_str() {
                BESTIARY => self.bestiary.can_go_back(),
                ITEMS => self.came_from.is_some(),
                _ => false,
            };
            put(stage, &format!("{DATA}.can-back"), can_back.into());
            let has_gold = ![ITEMS, HOUSES, BOSSTIARY, ARCHIVE].contains(&self.tab.as_str());
            put(stage, &format!("{DATA}.has-gold"), has_gold.into());
            let has_points = ![ITEMS, MAP, HOUSES, BOSSTIARY, BOSS_SLOTS, ARCHIVE].contains(&self.tab.as_str());
            put(stage, &format!("{DATA}.has-points"), has_points.into());
        }
        orders.extend(requests.into_iter().map(Order::Beasts));
        orders
    }

    fn show_items(&mut self, game: &Game, stage: &mut Stage, layouts: &Layouts) -> Option<Order> {
        if stage.text(&format!("{CHOICE}.tab")) != ITEMS {
            self.came_from = None;
            return None;
        }
        let order = self.items.update(game, stage, layouts);
        if self.came_from.is_some() && take(stage, "back").is_some() {
            stage.change(&format!("{CHOICE}.tab"), self.came_from.take().unwrap_or_default().into());
        }
        order
    }

    /// The bosses are asked for each time that their pages are seen, and when something new is known of one.
    fn turn_to(&mut self, tab: String) -> Option<BeastRequest> {
        let is_new = self.tab != tab;
        let has_news = std::mem::take(&mut self.learned_boss);
        self.tab = tab;
        match self.tab.as_str() {
            _ if !is_new && !has_news => None,
            BOSSTIARY => Some(BeastRequest::OpenBosses),
            BOSS_SLOTS => Some(BeastRequest::OpenBossPlaces),
            _ => None,
        }
    }

    fn count(&mut self, now: Instant, game: &Game, stage: &mut Stage, layouts: &Layouts) {
        if self.waits.update(today(), &game.races, stage, layouts) {
            self.boss_tracker.refresh();
        }
        let is_seen = [boss_waits::WINDOW, "bosstiary-tracker"].iter().any(|window| stage.interface.is_open(window));
        self.tick_at = (is_seen && self.waits.counts()).then(|| now + TICK);
    }

    pub fn wake_at(&self) -> Option<Instant> {
        [self.tick_at, self.difficulty.wake_at(), self.archive.wake_at(), self.houses.wake_at()]
            .into_iter()
            .flatten()
            .min()
    }
}

/// Seconds since 1970.
fn today() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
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
