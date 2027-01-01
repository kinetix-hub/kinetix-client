// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Everything that there is to say about a thing, for the page of the Cyclopedia and for who looks at it closely.

use super::{Item, ItemTypes, Message, Messages, Result};

/// What the message is about. The other kind is a player, with everything that is worn.
pub(super) const THINGS: u8 = 0;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Seen {
    pub name: String,
    pub item: Item,
    /// What is told, each with its name: "Weight" and "52.00 oz".
    pub about: Vec<(String, String)>,
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn closer(&mut self) -> Result<Message> {
        self.input.u8()?;
        let in_cyclopedia = self.input.flag()?;
        // Who wears it, which only matters for players.
        self.input.u32()?;
        let count = self.input.u8()?;
        let things = (0..count).map(|_| self.seen()).collect::<Result<_>>()?;
        Ok(Message::Closer { in_cyclopedia, things })
    }

    fn seen(&mut self) -> Result<Seen> {
        let (name, item) = (self.input.text()?, self.item()?);
        for _imbuement in 0..self.input.u8()? {
            self.input.u16()?;
        }
        let count = self.input.u8()?;
        let about = (0..count).map(|_| Ok((self.input.text()?, self.input.text()?))).collect::<Result<_>>()?;
        Ok(Seen { name, item, about })
    }
}
