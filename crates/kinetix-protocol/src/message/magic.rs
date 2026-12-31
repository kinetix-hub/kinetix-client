// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the action bars count on: the spells that the character knows, how long to wait for each, and what it carries.

use super::{Message, MessageProblem, Result};
use crate::bytes::Input;

/// Something that makes a spell different for this character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpellChange {
    pub spell: u16,
    pub part: SpellPart,
    /// Mana, or milliseconds.
    pub amount: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellPart {
    Mana,
    Wait,
    /// The first group of the spell and the second one.
    GroupWait,
    SecondGroupWait,
    /// One that this client does not know.
    Other(u8),
}

/// How many of a type are carried, wherever they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Carried {
    pub id: u16,
    pub tier: u8,
    pub amount: u32,
}

/// What helps the character without being asked, and when it can help again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passive {
    pub id: u8,
    pub state: PassiveState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassiveState {
    /// Seconds. Without `runs`, the time stands still.
    Wait { left: u32, whole: u32, runs: bool },
    /// How many times it can still help, and the most that it can.
    Count { left: u8, most: u8 },
}

impl Input<'_> {
    pub(super) fn passive(&mut self) -> Result<Message> {
        let (id, kind) = (self.u8()?, self.u8()?);
        let state = match kind {
            0 => PassiveState::Wait { left: self.u32()?, whole: self.u32()?, runs: self.flag()? },
            1 => PassiveState::Count { left: self.u8()?, most: self.u8()? },
            value => return Err(MessageProblem::Value { what: "the kind of a passive ability", value: value.into() }),
        };
        Ok(Message::Passive(Passive { id, state }))
    }

    pub(super) fn spells(&mut self) -> Result<Message> {
        let count = self.u16()?;
        Ok(Message::Spells((0..count).map(|_| Ok(self.u16()?)).collect::<Result<_>>()?))
    }

    pub(super) fn spell_changes(&mut self) -> Result<Message> {
        let count = self.u16()?;
        let changes = (0..count).map(|_| {
            let spell = self.u16()?;
            let part = match self.u8()? {
                0 => SpellPart::Mana,
                1 => SpellPart::Wait,
                2 => SpellPart::GroupWait,
                3 => SpellPart::SecondGroupWait,
                other => SpellPart::Other(other),
            };
            Ok(SpellChange { spell, part, amount: self.u32()?.cast_signed() })
        });
        Ok(Message::SpellChanges(changes.collect::<Result<_>>()?))
    }

    pub(super) fn belongings(&mut self) -> Result<Message> {
        let count = self.u16()?;
        let carried = (0..count).map(|_| Ok(Carried { id: self.u16()?, tier: self.u8()?, amount: self.amount()? }));
        Ok(Message::Belongings(carried.collect::<Result<_>>()?))
    }

    /// A number in one, two or four bytes, which its first two bits tell. The highest part comes first.
    fn amount(&mut self) -> Result<u32> {
        let first = self.u8()?;
        let more = match first >> 6 {
            0 => 0,
            1 => 1,
            _ => 3,
        };
        let start = u32::from(first & 0x3F);
        Ok(self.take(more)?.iter().fold(start, |amount, byte| amount << 8 | u32::from(*byte)))
    }
}
