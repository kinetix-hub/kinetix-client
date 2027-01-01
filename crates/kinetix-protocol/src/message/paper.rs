// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! Texts to read and to write: books, letters, signs and the lists of who can enter a house.

use super::{Item, ItemTypes, Message, Messages, Result};

/// What is written on an item.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Paper {
    /// Goes back with what is written.
    pub number: u32,
    pub item: Item,
    /// Letters that fit.
    pub most: u16,
    pub text: String,
    /// Empty when nobody knows.
    pub writer: String,
    /// The character of who wrote it came from another account a short time ago.
    pub was_traded: bool,
    /// Empty when nobody knows.
    pub date: String,
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn paper(&mut self) -> Result<Message> {
        let (number, item) = (self.input.u32()?, self.item()?);
        let (most, text, writer) = (self.input.u16()?, self.input.text()?, self.input.text()?);
        let (was_traded, date) = (self.input.flag()?, self.input.text()?);
        Ok(Message::Paper(Box::new(Paper { number, item, most, text, writer, was_traded, date })))
    }

    pub(super) fn name_list(&mut self) -> Result<Message> {
        let (kind, number) = (self.input.u8()?, self.input.u32()?);
        Ok(Message::NameList { kind, number, text: self.input.text()? })
    }
}
