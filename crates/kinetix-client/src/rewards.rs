// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character gets for coming every day: the wall of the daily rewards and the calendar of the anniversary.

mod calendar;
mod question;
#[cfg(test)]
mod tests;
mod wall;
mod words;

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use kinetix_protocol::{Calendar, DailyAnswer, DailyDeed, DailyGifts, DailyNews, DailyWall, Message};
use kinetix_protocol::{Order, RewardRequest};
use kinetix_ui::Value;

use crate::game::Game;
use crate::stage::Stage;
use calendar::{CALENDAR, MONTH};
use question::{Asked, QUESTION, Question};

pub const WINDOW: &str = "reward-wall";
const DATA: &str = "rewards";
/// What the player does in both windows.
const CHOICE: &str = "reward-choice";
/// How the server numbers what is paid here and what comes of it.
const ACCESS: u8 = 0x14;
const JOKERS: u8 = 0x15;
const COSMETIC_TOKENS: u8 = 0x59;
const WILDCARDS: u8 = 0x0A;
/// The times that are shown go by.
const TICK: Duration = Duration::from_secs(1);

/// What the character has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Purse {
    access: u64,
    jokers: u64,
    cosmetic: u64,
    wildcards: u64,
    has_premium: bool,
}

#[derive(Default)]
pub struct Rewards {
    gifts: DailyGifts,
    wall: DailyWall,
    past: Vec<DailyDeed>,
    is_waiting: bool,
    /// The server opened the wall, or ended it.
    came: Option<bool>,
    calendar: Option<(Calendar, Instant)>,
    calendar_came: bool,
    question: Option<Question>,
    purse: Purse,
    pointed: Option<words::Pointed>,
    language: String,
    is_stale: bool,
    was_past: bool,
    next_tick: Option<Instant>,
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

fn put(stage: &mut Stage, path: &str, value: Value) {
    if stage.value(path) != value {
        stage.change(path, value);
    }
}

/// Seconds since 1970.
fn today() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs().cast_signed())
}

impl Rewards {
    pub fn hear(&mut self, message: &Message, now: Instant) {
        match message {
            Message::Daily(news) => match &**news {
                DailyNews::Waiting(is_waiting) => self.is_waiting = *is_waiting,
                DailyNews::Gifts(gifts) => self.gifts = gifts.clone(),
                DailyNews::Wall(wall) => (self.wall, self.came) = (wall.clone(), Some(true)),
                DailyNews::Past(past) => self.past.clone_from(past),
                DailyNews::Closed => self.came = Some(false),
            },
            Message::Calendar(calendar) => {
                (self.calendar, self.calendar_came) = (Some(((**calendar).clone(), now)), true);
            }
            _ => return,
        }
        self.is_stale = true;
    }

    pub fn close(&mut self, stage: &mut Stage) {
        *self = Self::default();
        for data in [DATA, CALENDAR, CHOICE, QUESTION] {
            stage.change(data, Value::Nil);
        }
        for window in [WINDOW, MONTH, QUESTION] {
            stage.close(window);
        }
    }

    pub fn wake_at(&self) -> Option<Instant> {
        self.next_tick
    }

    /// Returns what to ask the server for.
    pub fn update(&mut self, now: Instant, game: &Game, stage: &mut Stage) -> Vec<Order> {
        let owned = |kind| game.state.resource(kind);
        let purse = Purse {
            access: owned(ACCESS),
            jokers: owned(JOKERS),
            cosmetic: owned(COSMETIC_TOKENS),
            wildcards: owned(WILDCARDS),
            has_premium: game.state.standing().has_premium,
        };
        if self.purse != purse || self.language != stage.interface.language() {
            (self.purse, self.is_stale) = (purse, true);
            stage.interface.language().clone_into(&mut self.language);
        }
        self.receive(stage);
        let request = self.obey(stage);
        let is_open = [WINDOW, MONTH].map(|window| stage.interface.is_open(window));
        let is_late = self.next_tick.is_some_and(|at| at <= now);
        let shows = std::mem::take(&mut self.is_stale) || is_late;
        put(stage, &format!("{DATA}.shines"), self.is_waiting.into());
        if is_open[0] {
            self.show_wall(shows, stage);
        }
        if is_open[1] && shows {
            self.show_calendar(now, stage);
        }
        if !is_open.contains(&true) {
            self.next_tick = None;
        } else if is_late || self.next_tick.is_none() {
            self.next_tick = Some(now + TICK);
        }
        request.map(Order::Reward).into_iter().collect()
    }

    /// Shows what the server told.
    fn receive(&mut self, stage: &mut Stage) {
        match self.came.take() {
            Some(true) if !stage.interface.is_open(WINDOW) => {
                stage.change(&format!("{CHOICE}.page"), Value::Nil);
                self.was_past = false;
                stage.open_window(WINDOW);
            }
            Some(false) => stage.close(WINDOW),
            _ => {}
        }
        if std::mem::take(&mut self.calendar_came) && !stage.interface.is_open(MONTH) {
            stage.open_window(MONTH);
        }
    }

    fn obey(&mut self, stage: &mut Stage) -> Option<RewardRequest> {
        if take(stage, "open").is_some() {
            if stage.interface.is_open(WINDOW) {
                stage.close(WINDOW);
            } else {
                return Some(RewardRequest::Open);
            }
        }
        if let Some(asked) = self.follow_question(stage) {
            return match asked {
                // It goes on as if the server had not asked.
                Asked::Anyway => self.take_gift(stage),
                Asked::Paying => Some(RewardRequest::Take { at_shrine: false }),
                Asked::OfCalendar(day) => Some(RewardRequest::TakeOfCalendar(day)),
            };
        }
        if take(stage, "take").is_some() && !self.is_locked() {
            return match &self.wall.answer {
                DailyAnswer::Free => self.take_gift(stage),
                DailyAnswer::Asks(text) => self.ask(Question::Warning(text.clone()), stage),
                DailyAnswer::Refused(text) => self.ask(Question::Refused(text.clone()), stage),
            };
        }
        if let Some(day) = take(stage, "day").and_then(|day| day.number()) {
            return self.take_of_calendar(day as usize, stage);
        }
        let is_past = stage.text(&format!("{CHOICE}.page")) == "past";
        let turns = is_past && !self.was_past;
        self.was_past = is_past;
        turns.then_some(RewardRequest::Past)
    }

    /// It is free at a shrine, and costs something far from it.
    fn take_gift(&mut self, stage: &mut Stage) -> Option<RewardRequest> {
        if self.wall.at_shrine {
            return Some(RewardRequest::Take { at_shrine: true });
        }
        self.ask(Question::Access(self.purse.access), stage)
    }

    fn take_of_calendar(&mut self, day: usize, stage: &mut Stage) -> Option<RewardRequest> {
        let (calendar, _) = self.calendar.as_ref()?;
        let number = u8::try_from(day).ok()?;
        let question = match calendar::question(calendar, day, self.purse.wildcards)? {
            calendar::Taking::Free => return Some(RewardRequest::TakeOfCalendar(number)),
            calendar::Taking::Loses(cards) => Question::Wildcards(number, cards),
            calendar::Taking::Replaces => Question::Replaces(number),
        };
        self.ask(question, stage)
    }

    fn ask(&mut self, question: Question, stage: &mut Stage) -> Option<RewardRequest> {
        question.open(stage);
        self.question = Some(question);
        None
    }

    /// What the player agreed with.
    fn follow_question(&mut self, stage: &mut Stage) -> Option<Asked> {
        let has_agreed = take(stage, "agreed").is_some();
        if !stage.interface.is_open(QUESTION) {
            self.question = None;
        }
        let question = if has_agreed { self.question.take()? } else { return None };
        stage.close(QUESTION);
        question.agreed()
    }

    fn is_locked(&self) -> bool {
        i64::from(self.wall.opens) > today()
    }

    fn show_wall(&mut self, shows: bool, stage: &mut Stage) {
        let now = today();
        if shows {
            let value = wall::shown(&self.gifts, &self.wall, self.purse, now, &stage.interface);
            for (name, value) in value {
                put(stage, &format!("{DATA}.{name}"), value);
            }
            let past = self.past.iter().map(|deed| wall::deed(deed, &stage.interface)).collect();
            put(stage, &format!("{DATA}.past"), Value::List(past));
        }
        let pointed = words::pointed(self.gifts.days.len(), &stage.interface);
        if std::mem::replace(&mut self.pointed, pointed) != pointed || shows {
            let about = |pointed| words::about(pointed, &self.gifts, &self.wall, self.purse, now, &stage.interface);
            let words = pointed.map(about).unwrap_or_default();
            put(stage, &format!("{DATA}.words"), words.into());
        }
    }

    fn show_calendar(&self, now: Instant, stage: &mut Stage) {
        let Some((calendar, since)) = &self.calendar else { return };
        let gone = now.saturating_duration_since(*since).as_secs();
        put(stage, CALENDAR, calendar::shown(calendar, gone, &stage.interface));
    }
}
