// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What the character keeps away: the stash, which only counts things, and the search in the locker.

use kinetix_core::ItemParts;

use super::{Item, ItemTypes, Message, MessageProblem, Messages, Result};
use crate::bytes::Input;

/// A kind of thing in the locker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stored {
    pub id: u16,
    /// Zero for what has none.
    pub tier: u8,
    /// The server stops counting at the last number that fits.
    pub amount: u16,
}

/// Where in the locker the things of one kind are.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Found {
    pub id: u16,
    pub tier: u8,
    /// How many there are, and the first ones of them.
    pub depot: (u32, Vec<Item>),
    pub inbox: (u32, Vec<Item>),
    pub stash: u32,
}

impl Input<'_> {
    pub(super) fn stash(&mut self) -> Result<Message> {
        let things = (0..self.u16()?).map(|_| Ok((self.u16()?, self.u32()?)));
        Ok(Message::Stash(things.collect::<Result<_>>()?))
    }
}

impl<T: ItemTypes> Messages<'_, T> {
    /// The number of a kind of thing and its tier.
    pub(super) fn kind(&mut self) -> Result<(u16, u8)> {
        let id = self.input.u16()?;
        let parts = self.types.parts(id).ok_or(MessageProblem::NoItem(id))?;
        Ok((id, if parts.has(ItemParts::TIER) { self.input.u8()? } else { 0 }))
    }

    pub(super) fn stored(&mut self) -> Result<Message> {
        let mut stored = Vec::new();
        for _ in 0..self.input.u16()? {
            let (id, tier) = self.kind()?;
            stored.push(Stored { id, tier, amount: self.input.u16()? });
        }
        Ok(Message::Stored(stored))
    }

    pub(super) fn found(&mut self) -> Result<Message> {
        let (id, tier) = self.kind()?;
        let mut place = || -> Result<(u32, Vec<Item>)> {
            let amount = self.input.u32()?;
            let items = (0..self.input.u8()?).map(|_| self.item()).collect::<Result<_>>()?;
            Ok((amount, items))
        };
        let (depot, inbox) = (place()?, place()?);
        let mut stash = 0;
        for _ in 0..self.input.u8()? {
            self.input.u16()?;
            stash = self.input.u32()?;
        }
        Ok(Message::Found(Box::new(Found { id, tier, depot, inbox, stash })))
    }
}
