// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The shrine where magic is put in things, and the window at the side that tells how long the magic of what is worn
//! lasts.

mod bench;
mod question;
mod shown;
#[cfg(test)]
mod tests;
pub mod tracker;

use std::collections::VecDeque;
use std::time::Instant;

use kinetix_protocol::{ImbuingRequest, Message, Order, Shrine};
use kinetix_ui::Value;

use crate::game::Game;
use crate::hands::Hands;
use crate::layouts::Layouts;
use crate::stage::{Asker, Stage};
use bench::Bench;
use question::Question;
use tracker::Tracker;

pub const WINDOW: &str = "imbuing";
const DATA: &str = "imbuing";
/// What the player does in the window.
const CHOICE: &str = "imbuing-choice";
/// How the server numbers the gold in the bank and with the character.
const GOLD: [u8; 2] = [0, 1];
/// The outcomes that are about this: done, not done and refused.
const OUTCOMES: [u8; 3] = [0, 1, 0x14];
const MOST_TOLD: usize = 8;

/// What decides what can be done besides what lies on the shrine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Means {
    gold: u64,
    has_premium: bool,
    language: String,
}

#[derive(Default)]
pub struct Imbuing {
    bench: Option<Bench>,
    /// What the server told since the window was last shown. `Some(None)` is the end of it.
    came: Option<Option<Shrine>>,
    /// What came of what was asked, still to be shown.
    told: VecDeque<String>,
    asked: Option<ImbuingRequest>,
    is_open: bool,
    /// The window is away while the player points at something.
    is_picking: bool,
    means: Means,
    is_stale: bool,
    pointed: Option<shown::Part>,
    tracker: Tracker,
}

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

impl Imbuing {
    pub fn hear(&mut self, message: &Message, now: Instant) {
        match message {
            Message::Shrine(shrine) => self.came = Some(Some(Shrine::clone(shrine))),
            Message::ShrineClosed => self.came = Some(None),
            Message::Outcome { kind, text, .. } if OUTCOMES.contains(kind) && self.told.len() < MOST_TOLD => {
                self.told.push_back(text.clone());
            }
            Message::WornImbuements(worn) => self.tracker.hear(worn, now),
            _ => {}
        }
    }

    pub fn open(&mut self, layouts: &Layouts) {
        self.tracker.open(layouts);
    }

    pub fn close(&mut self, stage: &mut Stage) {
        *self = Self::default();
        for path in [DATA, CHOICE, tracker::DATA, tracker::LAYOUT] {
            stage.change(path, Value::Nil);
        }
        for window in [WINDOW, question::WINDOW] {
            stage.close(window);
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.tracker.wake_at()
    }

    /// Returns what to ask the server for.
    pub fn update(
        &mut self,
        now: Instant,
        game: &Game,
        hands: &mut Hands,
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> Vec<Order> {
        let means = Means {
            gold: GOLD.into_iter().map(|kind| game.state.resource(kind)).fold(0, u64::saturating_add),
            has_premium: game.state.standing().has_premium,
            language: stage.interface.language().to_owned(),
        };
        if self.means != means {
            (self.means, self.is_stale) = (means, true);
        }
        let mut requests: Vec<_> = self.tracker.update(now, &game.appearances, stage, layouts).into_iter().collect();
        self.receive(hands, stage);
        requests.extend(self.follow_hands(hands, stage));
        requests.extend(self.follow_window(stage));
        if self.is_open {
            requests.extend(self.obey(hands, stage));
        }
        requests.extend(self.follow_question(stage));
        if self.is_open {
            let is_stale = std::mem::take(&mut self.is_stale);
            if let Some(bench) = self.bench.as_ref().filter(|_| is_stale) {
                put(stage, DATA, shown::window(bench, &self.means, &game.appearances, &stage.interface));
            }
            self.explain(is_stale, stage);
        }
        self.tell(stage);
        requests.into_iter().map(Order::Imbuing).collect()
    }

    /// Shows what the server told.
    fn receive(&mut self, hands: &mut Hands, stage: &mut Stage) {
        let Some(came) = self.came.take() else { return };
        if std::mem::take(&mut self.is_picking) {
            hands.stop_choosing(Asker::Imbuing);
        }
        self.asked = None;
        stage.close(question::WINDOW);
        stage.change(CHOICE, Value::Nil);
        self.is_stale = true;
        if let Some(shrine) = came {
            self.bench = Some(Bench::new(shrine, self.bench.take(), self.means.has_premium));
            stage.open_window(WINDOW);
            self.is_open = true;
        } else {
            self.bench = None;
            self.is_open = false;
            stage.close(WINDOW);
        }
    }

    /// The window comes back after the player pointed at something, or gave up.
    fn follow_hands(&mut self, hands: &mut Hands, stage: &mut Stage) -> Option<ImbuingRequest> {
        if !self.is_picking || hands.is_choosing(Asker::Imbuing) {
            return None;
        }
        self.is_picking = false;
        stage.open_window(WINDOW);
        self.is_open = true;
        hands.take_picked(Asker::Imbuing).map(|picked| ImbuingRequest::Choose(picked.target))
    }

    /// The player closed the window.
    fn follow_window(&mut self, stage: &mut Stage) -> Option<ImbuingRequest> {
        if !self.is_open || stage.interface.is_open(WINDOW) {
            return None;
        }
        self.is_open = false;
        self.asked = None;
        stage.close(question::WINDOW);
        self.bench = None;
        stage.change(CHOICE, Value::Nil);
        Some(ImbuingRequest::Close)
    }

    fn obey(&mut self, hands: &mut Hands, stage: &mut Stage) -> Option<ImbuingRequest> {
        let has_premium = self.means.has_premium;
        let bench = self.bench.as_mut()?;
        if let Some(place) = taken(stage, "place") {
            bench.select_place(place as usize, has_premium);
            self.is_stale = true;
        }
        if let Some(strength) = take(stage, "strength").and_then(|name| shown::strength_of(&name)) {
            bench.select_strength(strength, has_premium);
            self.is_stale = true;
        }
        if let Some(number) = taken(stage, "number") {
            bench.select(number);
            self.is_stale = true;
        }
        if take(stage, "act").is_some()
            && let Some((question, request)) = bench.asks(&self.means)
        {
            question.open(stage);
            self.asked = Some(request);
        }
        if take(stage, "pick").is_some() {
            self.is_picking = true;
            self.is_open = false;
            stage.close(WINDOW);
            hands.choose(Asker::Imbuing);
        }
        let wants_scroll = take(stage, "scroll").is_some();
        (wants_scroll && has_premium).then_some(ImbuingRequest::Scrolls)
    }

    fn follow_question(&mut self, stage: &mut Stage) -> Option<ImbuingRequest> {
        let is_agreed = take(stage, "agreed").is_some();
        self.asked?;
        if !stage.interface.is_open(question::WINDOW) {
            self.asked = None;
            return None;
        }
        if !is_agreed {
            return None;
        }
        stage.close(question::WINDOW);
        self.asked.take()
    }

    /// What came of it, one after the other.
    fn tell(&mut self, stage: &mut Stage) {
        if !self.told.is_empty() && !stage.interface.is_open(question::WINDOW) {
            self.told.pop_front().map(Question::Told).into_iter().for_each(|told| told.open(stage));
        }
    }

    /// Writes below what the pointer is over.
    fn explain(&mut self, is_stale: bool, stage: &mut Stage) {
        let pointed = self.bench.as_ref().and_then(|bench| shown::pointed(bench, &stage.interface));
        if std::mem::replace(&mut self.pointed, pointed) == pointed && !is_stale {
            return;
        }
        let words = self.bench.as_ref().zip(pointed).map(|(bench, part)| shown::words(part, bench, &stage.interface));
        put(stage, &format!("{DATA}.words"), words.unwrap_or_default().into());
    }
}
