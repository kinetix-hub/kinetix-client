// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! What a message is made of, for those that are only read to the end.

use kinetix_core::ItemParts;

use super::{ItemTypes, MessageProblem, Messages, Result};

/// A piece of a message. Lists hold what each of their items is made of.
#[derive(Debug, Clone, Copy)]
pub(super) enum Part {
    /// Numbers that nobody reads, by how many bytes they take.
    Bytes(usize),
    Text,
    Item,
    /// The type of an item, and its tier if the type has tiers.
    Ware,
    Figure,
    /// Several that are always together.
    All(&'static [Part]),
    /// Lists with their length in one, two and four bytes.
    Few(&'static [Part]),
    Many(&'static [Part]),
    Long(&'static [Part]),
    /// The same as `Many`, and what comes after it only when it is not empty.
    ManyAnd(&'static [Part], &'static [Part]),
    /// One byte, and the rest when it is not zero.
    If(&'static [Part]),
    /// The same with four bytes.
    IfNumber(&'static [Part]),
    /// One byte that says what comes next. Nothing does after those that are not here, as in the official client.
    Kind(&'static [(&'static [u8], &'static [Part])]),
    /// One byte, and so many of these as it has bits that are on.
    EachBit(&'static [Part]),
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn pass(&mut self, parts: &[Part]) -> Result<()> {
        for &part in parts {
            match part {
                Part::Bytes(count) => {
                    self.input.take(count)?;
                }
                Part::Text => {
                    self.input.text()?;
                }
                Part::Item => {
                    self.item()?;
                }
                Part::Ware => self.ware()?,
                Part::Figure => {
                    self.input.figure()?;
                }
                Part::All(parts) => self.pass(parts)?,
                Part::Few(parts) => {
                    let count = self.input.u8()?;
                    self.repeat(count.into(), parts)?;
                }
                Part::Many(parts) => {
                    let count = self.input.u16()?;
                    self.repeat(count.into(), parts)?;
                }
                Part::Long(parts) => {
                    let count = self.input.u32()?;
                    self.repeat(count, parts)?;
                }
                Part::ManyAnd(parts, after) => {
                    let count = self.input.u16()?;
                    self.repeat(count.into(), parts)?;
                    self.repeat(u32::from(count > 0), after)?;
                }
                Part::If(parts) => {
                    let is_there = self.input.flag()?;
                    self.repeat(is_there.into(), parts)?;
                }
                Part::IfNumber(parts) => {
                    let number = self.input.u32()?;
                    self.repeat(u32::from(number != 0), parts)?;
                }
                Part::Kind(kinds) => {
                    let kind = self.input.u8()?;
                    let found = kinds.iter().find(|(values, _)| values.contains(&kind));
                    self.pass(found.map_or(&[], |(_, parts)| parts))?;
                }
                Part::EachBit(parts) => {
                    let bits = self.input.u8()?;
                    self.repeat(bits.count_ones(), parts)?;
                }
            }
        }
        Ok(())
    }

    /// A length that is a lie ends with the message, because every item takes at least one byte.
    fn repeat(&mut self, count: u32, parts: &[Part]) -> Result<()> {
        (0..count).try_for_each(|_| self.pass(parts))
    }

    pub(super) fn ware(&mut self) -> Result<()> {
        let id = self.input.u16()?;
        let parts = self.types.parts(id).ok_or(MessageProblem::NoItem(id))?;
        self.input.take(parts.has(ItemParts::TIER).into())?;
        Ok(())
    }
}
