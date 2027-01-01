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
    /// The type of an item, and its tier if the type has tiers.
    Ware,
    Figure,
    /// Lists with their length in one and two bytes.
    Few(&'static [Part]),
    Many(&'static [Part]),
    /// One byte, and the rest when it is not zero.
    If(&'static [Part]),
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
                Part::Ware => self.ware()?,
                Part::Figure => {
                    self.input.figure()?;
                }
                Part::Few(parts) => {
                    let count = self.input.u8()?;
                    self.repeat(count.into(), parts)?;
                }
                Part::Many(parts) => {
                    let count = self.input.u16()?;
                    self.repeat(count.into(), parts)?;
                }
                Part::If(parts) => {
                    let is_there = self.input.flag()?;
                    self.repeat(is_there.into(), parts)?;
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
        self.tiered().map(drop)
    }

    /// The type of a thing, and its tier, which is zero for what has none.
    pub(super) fn tiered(&mut self) -> Result<(u16, u8)> {
        let id = self.input.u16()?;
        let parts = self.types.parts(id).ok_or(MessageProblem::NoItem(id))?;
        Ok((id, if parts.has(ItemParts::TIER) { self.input.u8()? } else { 0 }))
    }
}
