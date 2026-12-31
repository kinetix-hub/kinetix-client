// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The bot in the game: what the player chose for it, what it sees, what it asks for and what the windows say of it.
//!
//! What it does is decided in `kinetix-bot`. It always begins off, and is of one character.

mod choices;
mod chooser;
mod shown;
mod sight;

use std::rc::Rc;
use std::time::{Duration, Instant};

use kinetix_assets::{Appearances, Spells};
use kinetix_bot::{Bot, Doing, Healing};
use kinetix_protocol::{Aim, Order, Spot, Target};
use kinetix_state::State;
use kinetix_ui::Value;

use self::chooser::Chooser;
use self::sight::Sight;
use crate::action_bars::Waits;
use crate::layouts::Layouts;
use crate::stage::Stage;

const DATA: &str = "bot";
/// What the player turns and writes in the windows.
const CHOICES: &str = "layout.bot";
const ON: &str = "layout.bot.on";
/// Where it is kept. Only of this character: another one has other spells.
const PART: &str = "bot";
pub const WINDOW: &str = "bot";
/// Always seen while the bot is on.
const STATUS: &str = "bot-status";
const TERMS: &str = "bot-terms";
const ANSWER: &str = "bot-terms.answer";
/// Wherever the character has it.
const ANYWHERE: Spot = Spot::Worn(0);

pub struct Runner {
    spells: Rc<Spells>,
    bot: Bot,
    start: Instant,
    is_on: bool,
    /// The player read what it is to play with a bot.
    has_agreed: bool,
    healing: Healing,
    chooser: Chooser,
    /// The choices as they were last read.
    read: Value,
    shown: Value,
    /// What it did last, as the player reads it.
    last: Option<String>,
    /// Why it turned itself off.
    stopped: Option<&'static str>,
    next: Option<Instant>,
}

impl Runner {
    pub fn new(spells: Rc<Spells>) -> Self {
        Self {
            spells,
            bot: Bot::default(),
            start: Instant::now(),
            is_on: false,
            has_agreed: false,
            healing: choices::first(),
            chooser: Chooser::default(),
            read: Value::Nil,
            shown: Value::Nil,
            last: None,
            stopped: None,
            next: None,
        }
    }

    pub fn open(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let kept = layouts.read_own(PART);
        self.has_agreed = choices::has_agreed(kept.as_ref());
        self.healing = choices::open(kept);
        self.is_on = false;
        self.chooser = Chooser::default();
        [DATA, TERMS, chooser::WINDOW].iter().for_each(|data| stage.change(data, Value::Nil));
        stage.change(CHOICES, choices::value(&self.healing));
        self.read = stage.value(CHOICES);
        self.shown = Value::Nil;
    }

    /// Nothing of who played stays for the next character.
    pub fn close(&mut self, stage: &mut Stage) {
        [WINDOW, STATUS, TERMS, chooser::WINDOW].iter().for_each(|window| stage.close(window));
        stage.change(DATA, Value::Nil);
        stage.change(CHOICES, Value::Nil);
        *self = Self::new(std::mem::take(&mut self.spells));
    }

    pub fn toggle(stage: &mut Stage) {
        let is_on = stage.is_true(ON);
        stage.change(ON, (!is_on).into());
    }

    /// Turns it off because of something that happened. True when it was on.
    pub fn stop(&mut self, reason: &'static str, stage: &mut Stage) -> bool {
        let was_on = std::mem::take(&mut self.is_on);
        if was_on {
            println!("the bot stopped: {reason}");
            self.stopped = Some(reason);
            stage.change(ON, false.into());
            self.tell_state(stage);
        }
        was_on
    }

    fn milliseconds(&self, now: Instant) -> u64 {
        now.saturating_duration_since(self.start).as_millis() as u64
    }

    /// Follows the windows and says what it would do now. Who asks for it tells with `did` what was accepted.
    pub fn update(
        &mut self,
        now: Instant,
        (state, files, waits): (&State, &Appearances, &Waits),
        stage: &mut Stage,
        layouts: &Layouts,
    ) -> Vec<(Doing, Order)> {
        if self.read == Value::Nil {
            return Vec::new();
        }
        let spells = self.spells.clone();
        let sight = Sight { state, spells: &spells, waits, now };
        self.chooser.update(&sight, files, stage);
        self.follow(stage, layouts);
        if self.is_on && !stage.interface.is_open(STATUS) {
            stage.open_window(STATUS);
        }
        let is_seen = [WINDOW, STATUS].iter().any(|window| stage.interface.is_open(window));
        self.next = None;
        if !self.is_on && !is_seen {
            return Vec::new();
        }
        let friends = sight.friends(&self.healing);
        let view = sight.view(&friends, &self.healing);
        if is_seen {
            let shown = shown::data(&self.healing, &view, files, &stage.interface);
            if shown != self.shown {
                stage.change(&format!("{DATA}.healing"), shown.clone());
                self.shown = shown;
            }
            self.tell_state(stage);
        }
        if !self.is_on {
            return Vec::new();
        }
        let wanted = self.bot.decide(&self.healing, &view, self.milliseconds(now));
        self.next = sight.next();
        let own = state.greeting().map(|greeting| greeting.player);
        let order = |doing: Doing| {
            let order = match &doing {
                Doing::Cast { words, .. } => Order::Cast { words: words.clone(), aim: Aim::Ahead },
                Doing::Drink { potion } => {
                    Order::UseOn { what: Target { spot: ANYWHERE, id: *potion }, creature: own? }
                }
            };
            Some((doing, order))
        };
        wanted.into_iter().filter_map(order).collect()
    }

    /// What was asked for will leave.
    pub fn did(&mut self, doing: &Doing, now: Instant, files: &Appearances) {
        self.bot.did(doing, self.milliseconds(now));
        self.last = Some(match doing {
            Doing::Cast { words, .. } => words.clone(),
            Doing::Drink { potion } => shown::name_of(*potion, files),
        });
    }

    /// When something can be done again, or the server is late.
    pub fn wake_at(&self) -> Option<Instant> {
        let answer = self.bot.wake_at().filter(|_| self.is_on).map(|at| self.start + Duration::from_millis(at));
        self.next.into_iter().chain(answer).min()
    }

    /// What was turned or written in the windows.
    fn follow(&mut self, stage: &mut Stage, layouts: &Layouts) {
        let mut has_changed = false;
        if stage.interface.is_open(TERMS) && stage.is_true(ANSWER) {
            stage.close(TERMS);
            (self.has_agreed, has_changed) = (true, true);
            stage.change(ON, true.into());
        }
        let wants = stage.is_true(ON);
        if wants && !self.has_agreed {
            stage.change(ON, false.into());
            stage.change(TERMS, Value::Nil);
            stage.open_window(TERMS);
        } else if wants != self.is_on {
            println!("the bot is {}", if wants { "on" } else { "off" });
            (self.is_on, self.stopped) = (wants, None);
        }
        let read = stage.value(CHOICES);
        if read != self.read {
            let healing = choices::read(&read);
            has_changed |= healing != self.healing;
            self.healing = healing;
            self.read = read;
        }
        if has_changed {
            layouts.keep_own(PART, Some(choices::kept(&self.healing, self.has_agreed)));
        }
    }

    fn tell_state(&self, stage: &mut Stage) {
        let state = match (self.is_on, self.stopped) {
            (true, _) if !self.healing.is_on() => "idle",
            (true, _) => "on",
            (false, Some(reason)) => reason,
            (false, None) => "off",
        };
        let path = format!("{DATA}.state");
        if stage.text(&path) != state {
            stage.change(&path, state.into());
        }
        let (path, last) = (format!("{DATA}.last"), self.last.clone().map_or(Value::Nil, Value::from));
        if stage.value(&path) != last {
            stage.change(&path, last);
        }
    }
}

#[cfg(test)]
mod tests;
