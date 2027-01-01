// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Who is the best at each thing.

use super::{Message, Result};
use crate::bytes::Input;

/// A page of it, and how it was chosen.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Highscores {
    pub worlds: Vec<String>,
    /// Empty for all of them.
    pub world: String,
    /// Which kinds of worlds count. Without any, all do.
    pub kinds: Vec<u8>,
    /// How much the worlds are protected, or -1 for all.
    pub protection: i8,
    /// By number, where -1 is everyone.
    pub vocations: Vec<(i32, String)>,
    pub vocation: i32,
    pub categories: Vec<(u8, String)>,
    pub category: u8,
    /// From 1.
    pub page: u16,
    pub pages: u16,
    pub rows: Vec<Ranked>,
    /// The row to be seen first.
    pub chosen: Option<u8>,
    pub has_titles: bool,
    pub measure: Measure,
    /// Seconds since 1970.
    pub made_at: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ranked {
    pub rank: u32,
    pub name: String,
    /// Of loyalty.
    pub title: String,
    pub vocation: u8,
    pub world: String,
    pub level: u16,
    pub is_own: bool,
    pub points: u64,
}

/// What the points are called.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Measure {
    Level,
    #[default]
    Points,
    Score,
}

impl Input<'_> {
    /// `None` when there is nothing to show.
    pub(super) fn highscores(&mut self) -> Result<Message> {
        if self.u8()? != 0 {
            return Ok(Message::Highscores(None));
        }
        let all = Highscores {
            worlds: (0..self.u8()?).map(|_| Ok(self.text()?)).collect::<Result<_>>()?,
            world: self.text()?,
            kinds: (0..self.u8()?).map(|_| Ok(self.u8()?)).collect::<Result<_>>()?,
            protection: self.u8()?.cast_signed(),
            vocations: (0..self.u8()?).map(|_| Ok((self.u32()?.cast_signed(), self.text()?))).collect::<Result<_>>()?,
            vocation: self.u32()?.cast_signed(),
            categories: (0..self.u8()?).map(|_| Ok((self.u8()?, self.text()?))).collect::<Result<_>>()?,
            category: self.u8()?,
            page: self.u16()?,
            pages: self.u16()?,
            rows: (0..self.u8()?).map(|_| self.ranked()).collect::<Result<_>>()?,
            chosen: u8::try_from(self.u8()?.cast_signed()).ok(),
            has_titles: self.flag()?,
            measure: match self.u8()? {
                0 => Measure::Level,
                2 => Measure::Score,
                _ => Measure::Points,
            },
            made_at: self.u32()?,
        };
        Ok(Message::Highscores(Some(Box::new(all))))
    }

    fn ranked(&mut self) -> Result<Ranked> {
        Ok(Ranked {
            rank: self.u32()?,
            name: self.text()?,
            title: self.text()?,
            vocation: self.u8()?,
            world: self.text()?,
            level: self.u16()?,
            is_own: self.flag()?,
            points: self.u64()?,
        })
    }
}
