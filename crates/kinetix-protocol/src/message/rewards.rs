// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a character gets for coming every day, and the calendar of the anniversary.

use super::{Message, MessageProblem, Result};
use crate::bytes::Input;

/// What comes with a day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DailyGift {
    Thing { id: u16, name: String, amount: u8 },
    Wildcards(u8),
    Experience { minutes: u16, percent: u16 },
    CosmeticTokens(u8),
}

/// The days of the wall, which begin again after the last one.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DailyGifts {
    /// For those without a premium account, and for those with one.
    pub days: Vec<[Vec<DailyGift>; 2]>,
    /// For each day of the streak, the chance in a hundred to learn twice as much about a weapon.
    pub chances: Vec<u32>,
    pub streak: u16,
}

/// How many days were missed is how many jokers it takes to go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Streak {
    #[default]
    Taken,
    Lost {
        jokers: u16,
    },
    /// Until then, in seconds since 1970.
    Runs {
        until: u32,
        jokers: u16,
    },
    Paused,
    New,
}

/// Whether the gift of today can be taken.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum DailyAnswer {
    #[default]
    Free,
    /// Only after the player agrees with this.
    Asks(String),
    Refused(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DailyWall {
    /// It costs nothing at a shrine.
    pub at_shrine: bool,
    /// When the next gift can be taken, in seconds since 1970, or 0.
    pub opens: u32,
    /// The one that comes now, from 0.
    pub day: u8,
    pub answer: DailyAnswer,
    pub state: Streak,
    pub streak: u16,
}

/// A gift that was taken.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DailyDeed {
    /// Seconds since 1970.
    pub at: u32,
    /// Somebody of the support changed the streak.
    pub by_support: bool,
    pub text: String,
    pub streak: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DailyNews {
    /// Whether there is a gift to take.
    Waiting(bool),
    Gifts(DailyGifts),
    Wall(DailyWall),
    Past(Vec<DailyDeed>),
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CalendarGift {
    /// Tenths of one in a hundred when `is_percent`.
    pub amount: u32,
    pub is_percent: bool,
    pub text: String,
    pub kind: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalendarState {
    Taken,
    Missed,
    Open,
    #[default]
    Later,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CalendarDay {
    pub gifts: Vec<CalendarGift>,
    pub state: CalendarState,
    /// It would end what another day gave.
    pub replaces: bool,
    pub is_today: bool,
    /// Until it opens or is gone.
    pub seconds: Option<u32>,
}

/// The calendar of the anniversary.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Calendar {
    pub has_hint: bool,
    /// How much more experience the days that were taken give, in a hundred.
    pub experience: u8,
    pub most_wildcards: u8,
    pub days: Vec<CalendarDay>,
}

impl Input<'_> {
    fn daily_gifts(&mut self) -> Result<Vec<DailyGift>> {
        let count = self.u8()?;
        let gift = |_| {
            Ok(match self.u8()? {
                1 => DailyGift::Thing { id: self.u16()?, name: self.text()?, amount: self.u8()? },
                2 => DailyGift::Wildcards(self.u8()?),
                3 => DailyGift::Experience { minutes: self.u16()?, percent: self.u16()? },
                4 => DailyGift::CosmeticTokens(self.u8()?),
                value => return Err(MessageProblem::Value { what: "the kind of a daily gift", value: value.into() }),
            })
        };
        (0..count).map(gift).collect()
    }

    fn daily_wall(&mut self) -> Result<DailyWall> {
        let (at_shrine, opens, day) = (self.flag()?, self.u32()?, self.u8()?);
        let answer = match self.u8()? {
            0 => DailyAnswer::Free,
            1 => DailyAnswer::Asks(self.text()?),
            _ => DailyAnswer::Refused(self.text()?),
        };
        let state = match self.u8()? {
            0 => Streak::Taken,
            1 => Streak::Lost { jokers: self.u16()? },
            2 => Streak::Runs { until: self.u32()?, jokers: self.u16()? },
            3 => Streak::Paused,
            4 => Streak::New,
            value => return Err(MessageProblem::Value { what: "the streak of daily gifts", value: value.into() }),
        };
        Ok(DailyWall { at_shrine, opens, day, answer, state, streak: self.u16()? })
    }

    pub(super) fn daily(&mut self, code: u8) -> Result<Message> {
        let news = match code {
            0xDE => DailyNews::Waiting(self.flag()?),
            0xE2 => DailyNews::Wall(self.daily_wall()?),
            0xE4 => {
                let count = self.u8()?;
                let days = (0..count).map(|_| Ok([self.daily_gifts()?, self.daily_gifts()?])).collect::<Result<_>>()?;
                let count = self.u8()?;
                let chances = (0..count).map(|_| Ok(self.u32()?)).collect::<Result<_>>()?;
                DailyNews::Gifts(DailyGifts { days, chances, streak: self.u16()? })
            }
            0xE5 => {
                let count = self.u8()?;
                let deed = |_| {
                    let (at, by_support) = (self.u32()?, self.u8()? == 1);
                    Ok(DailyDeed { at, by_support, text: self.text()?, streak: self.u16()? })
                };
                DailyNews::Past((0..count).map(deed).collect::<Result<_>>()?)
            }
            _ => DailyNews::Closed,
        };
        Ok(Message::Daily(Box::new(news)))
    }

    fn calendar_day(&mut self) -> Result<CalendarDay> {
        let count = self.u8()?;
        let gift = |_| {
            let (amount, is_percent) = (self.u32()?, self.u8()? == b'%');
            Ok(CalendarGift { amount, is_percent, text: self.text()?, kind: self.u8()? })
        };
        let gifts = (0..count).map(gift).collect::<Result<_>>()?;
        let state = match self.u8()? {
            0 => CalendarState::Taken,
            1 => CalendarState::Missed,
            2 => CalendarState::Open,
            3 => CalendarState::Later,
            value => return Err(MessageProblem::Value { what: "the state of a day", value: value.into() }),
        };
        let (replaces, is_today) = (self.flag()?, self.flag()?);
        let seconds = if self.flag()? { Some(self.u32()?) } else { None };
        Ok(CalendarDay { gifts, state, replaces, is_today, seconds })
    }

    pub(super) fn calendar(&mut self) -> Result<Message> {
        let (has_hint, experience, most_wildcards) = (self.flag()?, self.u8()?, self.u8()?);
        let count = self.u8()?;
        let days = (0..count).map(|_| self.calendar_day()).collect::<Result<_>>()?;
        Ok(Message::Calendar(Box::new(Calendar { has_hint, experience, most_wildcards, days })))
    }
}
