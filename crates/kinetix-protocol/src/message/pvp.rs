// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a fight between players costs: the kills that were not justified, and what protects who dies.

use super::{Message, MessageProblem, Result};
use crate::bytes::Input;

/// Everything is lost.
const WHOLE: u8 = 255;

/// What a death takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toll {
    /// How much of the usual, in hundredths. It is less after an unfair fight.
    Part(u8),
    /// Nothing, because of the Adventurer's Blessing.
    Blessed,
    /// Nothing, because of where it was.
    Free,
}

/// The kills that were not justified in a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Unjustified {
    /// How close the next skull is, in percent.
    pub progress: u8,
    /// Whole kills until it.
    pub left: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Unjust {
    /// In 24 hours, 7 days and 30 days.
    pub times: [Unjustified; 3],
    /// Days that the skull still stays.
    pub skull_days: u8,
}

/// What the button of the blessings shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Blessed {
    /// One bit for each blessing.
    pub marks: u16,
    pub level: BlessedLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BlessedLevel {
    #[default]
    Grey,
    Gold,
    Green,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Blessing {
    /// The bit of the blessing.
    pub id: u16,
    pub charges: u8,
    /// How many of them came from the store.
    pub from_store: u8,
}

/// How likely something is lost, in percent.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Chances {
    pub container: f32,
    pub items: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlessingEvent {
    /// Seconds since 1970.
    pub at: u32,
    pub is_gain: bool,
    pub text: String,
}

/// Everything about the blessings, which comes when it is asked for. The numbers are percents.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Blessings {
    pub all: Vec<Blessing>,
    pub is_promoted: bool,
    /// How much less is lost by who is promoted.
    pub promotion: u8,
    /// How much less experience is lost in a fight against players, at least and at most, and in one against monsters.
    pub saved_from_players: (u8, u8),
    pub saved_from_monsters: u8,
    pub against_players: Chances,
    pub against_monsters: Chances,
    /// Red or black, with which everything is lost.
    pub has_skull: bool,
    pub has_amulet: bool,
    pub past: Vec<BlessingEvent>,
}

impl Input<'_> {
    pub(super) fn toll(&mut self) -> Result<Toll> {
        Ok(match self.u8()? {
            0 => Toll::Part(self.u8()?),
            1 => Toll::Blessed,
            2 => Toll::Free,
            value => return Err(MessageProblem::Value { what: "the kind of a death", value: value.into() }),
        })
    }

    pub(super) fn unjust(&mut self) -> Result<Message> {
        let mut unjust = Unjust::default();
        for time in &mut unjust.times {
            *time = Unjustified { progress: self.u8()?, left: self.u8()? };
        }
        unjust.skull_days = self.u8()?;
        Ok(Message::Unjust(unjust))
    }

    pub(super) fn blessed(&mut self) -> Result<Message> {
        let marks = self.u16()?;
        let level = match self.u8()? {
            1 => BlessedLevel::Grey,
            2 => BlessedLevel::Gold,
            3 => BlessedLevel::Green,
            value => return Err(MessageProblem::Value { what: "the level of the blessings", value: value.into() }),
        };
        Ok(Message::Blessed(Blessed { marks, level }))
    }

    pub(super) fn blessings(&mut self) -> Result<Message> {
        let count = self.u8()?;
        let all = (0..count).map(|_| Ok(Blessing { id: self.u16()?, charges: self.u8()?, from_store: self.u8()? }));
        let all = all.collect::<Result<_>>()?;
        let mut blessings = Blessings {
            all,
            is_promoted: self.flag()?,
            promotion: self.u8()?,
            saved_from_players: (self.u8()?, self.u8()?),
            saved_from_monsters: self.u8()?,
            against_players: self.chances()?,
            against_monsters: self.chances()?,
            has_skull: self.flag()?,
            has_amulet: self.flag()?,
            past: Vec::new(),
        };
        let count = self.u8()?;
        let past = (0..count).map(|_| {
            let (at, kind) = (self.u32()?, self.u8()?);
            // 0 and 5 are the ones that the official client writes in red.
            Ok(BlessingEvent { at, is_gain: !matches!(kind, 0 | 5), text: self.text()? })
        });
        blessings.past = past.collect::<Result<_>>()?;
        Ok(Message::Blessings(Box::new(blessings)))
    }

    /// The items are ten times safer than the container, unless everything is lost.
    fn chances(&mut self) -> Result<Chances> {
        Ok(match self.u8()? {
            WHOLE => Chances { container: 100.0, items: 100.0 },
            chance => Chances { container: chance.into(), items: f32::from(chance) / 10.0 },
        })
    }
}
