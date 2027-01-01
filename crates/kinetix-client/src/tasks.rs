// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The task board: creatures to hunt for a prize, the tasks of the week and the shop where their points are spent.

mod bounties;
mod places;
mod question;
mod shop;
#[cfg(test)]
mod tests;
mod tracker;
mod week;

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kinetix_protocol::{Bounties, BountyStage, Message, Order, TaskNews, TaskOffer, TaskRequest, WeeklyTasks};
use kinetix_ui::{Interface, Value};
use winit::keyboard::KeyCode;

use crate::game::Game;
use crate::stage::Stage;
use places::Places;
use question::Asked;

pub const WINDOW: &str = "task-board";
const DATA: &str = "task-board";
/// What the player does in the window.
const CHOICE: &str = "task-choice";
/// How the server numbers the points of each kind.
const POINTS: [u8; 4] = [0x56, 0x32, 0x57, 0x5A];
const DIFFICULTIES: [&str; 4] = ["beginner", "adept", "expert", "master"];
/// The level that each of them asks for, which the official client also has in itself.
const LEVELS: [u16; 4] = [0, 30, 150, 400];
/// Nothing else is asked before the answer comes, or this long passes.
const PATIENCE: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Page {
    #[default]
    Bounties,
    Week,
    Shop,
}

impl Page {
    fn named(name: &str) -> Self {
        match name {
            "week" => Self::Week,
            "shop" => Self::Shop,
            _ => Self::Bounties,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Bounties => "bounties",
            Self::Week => "week",
            Self::Shop => "shop",
        }
    }

    fn request(self) -> TaskRequest {
        match self {
            Self::Bounties => TaskRequest::ShowBounties,
            Self::Week => TaskRequest::ShowWeek,
            Self::Shop => TaskRequest::ShowShop,
        }
    }
}

/// What the tasks gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Purse {
    bounty: u64,
    hunting: u64,
    soulseals: u64,
    elite: u64,
}

#[derive(Default)]
pub struct Tasks {
    bounties: Option<Bounties>,
    week: Option<WeeklyTasks>,
    offers: Option<Vec<TaskOffer>>,
    purse: Purse,
    level: u16,
    /// Beginners have none.
    is_allowed: bool,
    page: Page,
    places: Places,
    /// How hard the next bounties are and whether they are elite ones, as the window has it, which may be older than
    /// what the server told. `None` before it is shown.
    setup: Option<(u8, bool)>,
    asked: Option<Asked>,
    waits_until: Option<Instant>,
    is_open: bool,
    is_stale: bool,
    wake_at: Option<Instant>,
}

/// Takes what was pressed, so that it is done only once.
fn take(stage: &mut Stage, name: &str) -> Option<Value> {
    let path = format!("{CHOICE}.{name}");
    let value = stage.value(&path);
    if value == Value::Nil {
        return None;
    }
    stage.change(&path, Value::Nil);
    Some(value)
}

fn taken(stage: &mut Stage, name: &str) -> Option<u32> {
    take(stage, name)?.number().map(|number| number as u32)
}

fn put(stage: &mut Stage, path: &str, value: Value) {
    if stage.value(path) != value {
        stage.change(path, value);
    }
}

fn amount(amount: u64) -> Value {
    Value::Number(amount as f64)
}

/// Seconds since 1970.
fn today() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs())
}

/// Each difficulty, with what it is made of and whether the character may choose it.
fn difficulties(hardest: u8, interface: &Interface) -> Value {
    let one = |((place, name), level): ((u8, &str), u16)| {
        let level = [("level", u32::from(level).into())];
        Value::map([
            ("name", name.into()),
            ("number", u32::from(place).into()),
            ("hint", interface.translate(&format!("task-board.difficulty-hints.{name}"), &level).into()),
            ("is-locked", (place > hardest).into()),
        ])
    };
    Value::List((0..).zip(DIFFICULTIES).zip(LEVELS).map(one).collect())
}

impl Tasks {
    /// The arrows go through the creatures while the pointer is over their list. Returns whether the key was for it.
    pub fn key(code: KeyCode, stage: &mut Stage) -> bool {
        let steps = match code {
            KeyCode::ArrowUp => -1.0,
            KeyCode::ArrowDown => 1.0,
            _ => return false,
        };
        if !stage.interface.is_open(WINDOW) || !stage.interface.is_pointed("#task-board .task-names") {
            return false;
        }
        let path = format!("{CHOICE}.steps");
        let before = stage.number(&path).unwrap_or_default();
        stage.change(&path, (before + steps).into());
        true
    }

    pub fn hear(&mut self, message: &Message) {
        match message {
            Message::Standing(standing) => self.is_allowed = standing.has_prey,
            Message::Tasks(news) => {
                match &**news {
                    TaskNews::Bounties(bounties) => self.bounties = Some(bounties.clone()),
                    TaskNews::Week(week) => self.week = Some(week.clone()),
                    TaskNews::Shop(offers) => self.offers = Some(offers.clone()),
                }
                (self.is_stale, self.waits_until) = (true, None);
            }
            _ => {}
        }
    }

    pub fn close(&mut self, stage: &mut Stage) {
        *self = Self::default();
        for path in [DATA, CHOICE, tracker::BOUNTY, tracker::WEEK] {
            stage.change(path, Value::Nil);
        }
        for window in [WINDOW, question::WINDOW, question::PURCHASE] {
            stage.close(window);
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.wake_at
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: Instant, game: &Game, stage: &mut Stage) -> Vec<Order> {
        let [bounty, hunting, soulseals, elite] = POINTS.map(|kind| game.state.resource(kind));
        let (purse, level) = (Purse { bounty, hunting, soulseals, elite }, game.state.player().level);
        if (self.purse, self.level) != (purse, level) || self.wake_at.is_some_and(|at| at <= now) {
            (self.purse, self.level, self.is_stale) = (purse, level, true);
        }
        let mut requests = Vec::new();
        requests.extend(self.follow_window(stage));
        if self.is_open {
            requests.extend(self.follow_page(stage));
            requests.extend(self.obey(now, game, stage));
        }
        requests.extend(self.follow_question(stage));
        if self.is_open || stage.interface.is_open(tracker::WINDOW) {
            if std::mem::take(&mut self.is_stale) {
                self.show(now, game, stage);
                tracker::show(self.bounties.as_ref(), self.week.as_ref(), &game.races, stage);
            }
        } else {
            // It is made again when one of the windows opens.
            (self.is_stale, self.wake_at) = (true, None);
        }
        requests.into_iter().map(Order::Tasks).collect()
    }

    fn follow_window(&mut self, stage: &mut Stage) -> Option<TaskRequest> {
        let is_open = stage.interface.is_open(WINDOW);
        if std::mem::replace(&mut self.is_open, is_open) == is_open {
            return None;
        }
        (self.is_stale, self.setup, self.waits_until) = (true, None, None);
        if !is_open {
            self.places = Places::default();
            stage.change(CHOICE, Value::Nil);
            return None;
        }
        if !self.is_allowed {
            self.is_open = false;
            stage.close(WINDOW);
            question::tell("not-yet", stage);
            return None;
        }
        // Who opens it may have chosen the page.
        self.page = Page::named(&stage.text(&format!("{CHOICE}.page")));
        put(stage, &format!("{CHOICE}.page"), self.page.name().into());
        Some(self.page.request())
    }

    fn follow_page(&mut self, stage: &mut Stage) -> Option<TaskRequest> {
        let page = Page::named(&stage.text(&format!("{CHOICE}.page")));
        if std::mem::replace(&mut self.page, page) == page {
            return None;
        }
        self.is_stale = true;
        stage.change(&format!("{CHOICE}.filter"), Value::Nil);
        Some(page.request())
    }

    fn obey(&mut self, now: Instant, game: &Game, stage: &mut Stage) -> Option<TaskRequest> {
        let is_shown = stage.is_true(&format!("{CHOICE}.places"));
        self.is_stale |= self.places.follow(is_shown, &stage.text(&format!("{CHOICE}.filter")));
        if let Some(steps) = take(stage, "steps").and_then(|steps| steps.number()) {
            self.places.step(steps as isize, self.bounties.as_ref(), &game.races);
            self.is_stale = true;
        }
        if let Some(race) = taken(stage, "race") {
            self.places.pick(race as u16);
            self.is_stale = true;
        }
        // What is pressed before the answer comes is let go, but a new difficulty is only sent later.
        let pressed = self.pressed(game, stage);
        if self.waits_until.is_some_and(|until| until > now) {
            return None;
        }
        let wanted = pressed.or_else(|| self.set_up(stage));
        if wanted.is_some() {
            self.waits_until = Some(now + PATIENCE);
        }
        wanted
    }

    /// What is asked for without a question before it.
    fn pressed(&mut self, game: &Game, stage: &mut Stage) -> Option<TaskRequest> {
        let small = |number: u32| number as u8;
        if let Some(index) = taken(stage, "deliver").map(small) {
            self.asked = self.week.as_ref().and_then(|week| question::deliver(week, index, &game.appearances, stage));
        }
        if let Some(index) = taken(stage, "buy") {
            let offer = self.offers.as_ref().and_then(|offers| offers.get(index as usize));
            self.asked = offer.map(|offer| question::buy(offer, index as u16, game, stage));
        }
        if take(stage, "reroll").is_some() {
            let tasks = self.bounties.iter().flat_map(|bounties| &bounties.tasks);
            if tasks.into_iter().any(|task| task.stage == BountyStage::Hunted) {
                self.asked = Some(question::reroll(stage));
            } else {
                return Some(TaskRequest::Reroll);
            }
        }
        let plain = [
            ("claim", TaskRequest::ClaimReward),
            ("token", TaskRequest::ClaimReroll),
            ("open-place", TaskRequest::OpenPlace),
        ];
        if let Some((_, request)) = plain.into_iter().find(|(name, _)| take(stage, name).is_some()) {
            return Some(request);
        }
        if let Some(index) = taken(stage, "select").map(small) {
            return Some(TaskRequest::Select(index));
        }
        if let Some(gift) = taken(stage, "rise").map(small) {
            return Some(TaskRequest::Upgrade(gift));
        }
        if let Some(difficulty) = taken(stage, "week").map(small) {
            return Some(TaskRequest::ChooseWeek(difficulty));
        }
        for (name, is_wanted) in [("wanted", true), ("unwanted", false)] {
            if let Some(place) = taken(stage, name) {
                return self.places.change(self.bounties.as_ref()?, place as u16, is_wanted);
            }
        }
        None
    }

    /// How hard the next bounties are, which the window changes by itself.
    fn set_up(&mut self, stage: &mut Stage) -> Option<TaskRequest> {
        let before = self.setup?;
        let difficulty = stage.text(&format!("{DATA}.bounties.difficulty"));
        let difficulty = (0..).zip(DIFFICULTIES).find(|(_, name)| *name == difficulty).map_or(before.0, |(at, _)| at);
        let chosen = (difficulty, stage.is_true(&format!("{DATA}.bounties.is-elite")));
        if chosen == before {
            return None;
        }
        self.setup = Some(chosen);
        Some(TaskRequest::ChooseBounties { difficulty: chosen.0, is_elite: chosen.1 })
    }

    fn follow_question(&mut self, stage: &mut Stage) -> Option<TaskRequest> {
        let is_agreed = take(stage, "agreed").is_some();
        let asked = self.asked?;
        if !stage.interface.is_open(asked.window) {
            self.asked = None;
            return None;
        }
        if !is_agreed {
            return None;
        }
        stage.close(asked.window);
        self.asked = None;
        Some(asked.request)
    }

    fn show(&mut self, now: Instant, game: &Game, stage: &mut Stage) {
        self.wake_at = None;
        let purse = [
            ("bounty", amount(self.purse.bounty)),
            ("hunting", amount(self.purse.hunting)),
            ("soulseals", amount(self.purse.soulseals)),
            ("elite", amount(self.purse.elite)),
        ];
        put(stage, &format!("{DATA}.purse"), Value::map(purse));
        let pages = [Page::Bounties, Page::Week, Page::Shop].map(|page| page.name().into());
        put(stage, &format!("{DATA}.pages"), Value::List(pages.into()));
        if !self.is_open {
            return;
        }
        match self.page {
            Page::Bounties => {
                let Some(bounties) = &self.bounties else { return };
                let hardest = LEVELS.iter().skip(1).filter(|level| **level <= self.level).count() as u8;
                let value = bounties::shown(bounties, hardest, &game.races, &stage.interface);
                put(stage, &format!("{DATA}.bounties"), value);
                self.setup = Some((bounties.difficulty, bounties.is_elite));
                let places = self.places.shown(bounties, self.purse.bounty, &game.races, &stage.interface);
                put(stage, &format!("{DATA}.places"), places);
            }
            Page::Week => {
                let Some(week) = &self.week else { return };
                let left = u64::from(week.ends_at).saturating_sub(today());
                let value = week::shown(week, left, &game.races, &game.appearances, &stage.interface);
                put(stage, &format!("{DATA}.week"), value);
                self.wake_at = week::next_change(left).map(|seconds| now + Duration::from_secs(seconds));
            }
            Page::Shop => {
                let Some(offers) = &self.offers else { return };
                let own = game.own().and_then(|own| game.state.creatures().get(own)).map(|own| own.outfit);
                let value = shop::shown(offers, self.purse, own.as_ref(), &stage.interface);
                put(stage, &format!("{DATA}.offers"), value);
            }
        }
    }
}
