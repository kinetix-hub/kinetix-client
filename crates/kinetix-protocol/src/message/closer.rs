// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Everything that there is to say about a thing, for the page of the Cyclopedia and for who looks at it closely.

use super::{Item, ItemTypes, Message, Messages, Outfit, Result};
use crate::bytes::Input;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Seen {
    pub name: String,
    pub item: Item,
    /// The pictures of the magic that was put in it.
    pub imbuements: Vec<u16>,
    /// What is told, each with its name: "Weight" and "52.00 oz".
    pub about: Vec<(String, String)>,
}

/// Something that a player wears, in one of the places of the body.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WornThing {
    pub slot: u8,
    pub thing: Seen,
}

/// A player as who looks closely at it sees it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Worn {
    pub name: String,
    pub outfit: Outfit,
    pub things: Vec<WornThing>,
    pub about: Vec<(String, String)>,
}

/// Who may look closely at whom: the character and another player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Closeness {
    /// The player asked for it.
    pub is_asked: bool,
    /// The character may look at the player.
    pub may_look: bool,
    /// The player may look at the character.
    pub is_allowed: bool,
}

/// The window where things that were asked about are told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloserWindow {
    Inspection,
    Cyclopedia,
    Proficiency,
}

impl Input<'_> {
    pub(super) fn closeness(&mut self) -> Result<Closeness> {
        let state = self.u8()?;
        let has = |bit: u8| state & bit != 0;
        Ok(Closeness { is_asked: has(1), may_look: has(4), is_allowed: has(8) })
    }

    fn told(&mut self) -> Result<Vec<(String, String)>> {
        let count = self.u8()?;
        (0..count).map(|_| Ok((self.text()?, self.text()?))).collect()
    }
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn closer(&mut self) -> Result<Message> {
        // About things, or about a player with everything that is worn.
        let is_player = self.input.flag()?;
        let window = match self.input.u8()? {
            1 => CloserWindow::Cyclopedia,
            2 => CloserWindow::Proficiency,
            _ => CloserWindow::Inspection,
        };
        let player = self.input.u32()?;
        if is_player {
            return Ok(Message::CloserPlayer { player, worn: Box::new(self.worn()?) });
        }
        let count = self.input.u8()?;
        let things = (0..count).map(|_| self.seen()).collect::<Result<_>>()?;
        Ok(Message::Closer { window, things })
    }

    pub(super) fn worn(&mut self) -> Result<Worn> {
        let count = self.input.u8()?;
        let things = (0..count).map(|_| Ok(WornThing { slot: self.input.u8()?, thing: self.seen()? }));
        let things = things.collect::<Result<_>>()?;
        Ok(Worn { things, name: self.input.text()?, outfit: self.input.figure()?, about: self.input.told()? })
    }

    fn seen(&mut self) -> Result<Seen> {
        let (name, item) = (self.input.text()?, self.item()?);
        let count = self.input.u8()?;
        let imbuements = (0..count).map(|_| Ok(self.input.u16()?)).collect::<Result<_>>()?;
        Ok(Seen { name, item, imbuements, about: self.input.told()? })
    }
}
