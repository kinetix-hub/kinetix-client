// Kinetix Client - Copyright (C) 2026 Lucas Giovanni (https://github.com/lucasgiovannibr)
// SPDX-License-Identifier: GPL-3.0-only

//! The shrine where magic is put in things, and what is left of the magic of those that are worn.

use kinetix_core::ItemParts;

use super::{Item, ItemTypes, Message, MessageProblem, Messages, Result};
use crate::bytes::Input;

/// Something that is used up to imbue.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ingredient {
    pub id: u16,
    pub name: String,
    pub amount: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Imbuement {
    pub number: u32,
    pub name: String,
    pub about: String,
    /// From 0, which is basic, to 2.
    pub strength: u8,
    pub icon: u16,
    /// How long it lasts when it is new.
    pub seconds: u32,
    pub ingredients: Vec<Ingredient>,
    /// In gold.
    pub price: u32,
}

/// One that is in a thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imbued {
    pub imbuement: Imbuement,
    pub left: u32,
    /// Gold to take it away.
    pub removal: u32,
}

/// What lies on the shrine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum OnShrine {
    #[default]
    Nothing,
    Thing {
        id: u16,
        tier: u8,
        /// Each place for an imbuement.
        places: Vec<Option<Imbued>>,
    },
    Scroll {
        has_room: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shrine {
    pub lies: OnShrine,
    pub has_blank_scroll: bool,
    pub offers: Vec<Imbuement>,
    /// How many the character has of each ingredient.
    pub owned: Vec<(u16, u16)>,
}

/// What is left of an imbuement of something that is worn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lasting {
    pub name: String,
    pub icon: u16,
    pub left: u32,
    /// Its time passes now.
    pub runs: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WornImbuements {
    pub slot: u8,
    pub item: Item,
    pub places: Vec<Option<Lasting>>,
}

impl Input<'_> {
    fn imbuement(&mut self) -> Result<Imbuement> {
        let mut imbuement = Imbuement {
            number: self.u32()?,
            name: self.text()?,
            about: self.text()?,
            strength: self.u8()?,
            icon: self.u16()?,
            seconds: self.u32()?,
            ..Imbuement::default()
        };
        for _ in 0..self.u8()? {
            let ingredient = Ingredient { id: self.u16()?, name: self.text()?, amount: self.u16()? };
            imbuement.ingredients.push(ingredient);
        }
        imbuement.price = self.u32()?;
        Ok(imbuement)
    }

    fn imbued(&mut self) -> Result<Option<Imbued>> {
        if !self.flag()? {
            return Ok(None);
        }
        Ok(Some(Imbued { imbuement: self.imbuement()?, left: self.u32()?, removal: self.u32()? }))
    }

    fn lasting(&mut self) -> Result<Option<Lasting>> {
        if !self.flag()? {
            return Ok(None);
        }
        Ok(Some(Lasting { name: self.text()?, icon: self.u16()?, left: self.u32()?, runs: self.flag()? }))
    }

    /// What came of something done in a window, some with a number.
    pub(super) fn outcome(&mut self) -> Result<Message> {
        let (kind, text) = (self.u8()?, self.text()?);
        let value = match kind {
            0x50 => self.u32()?,
            0x5A => self.u8()?.into(),
            _ => 0,
        };
        Ok(Message::Outcome { kind, text, value })
    }
}

impl<T: ItemTypes> Messages<'_, T> {
    pub(super) fn shrine(&mut self) -> Result<Message> {
        let (kind, has_blank_scroll) = (self.input.u8()?, self.input.flag()?);
        let lies = match kind {
            0 => OnShrine::Nothing,
            1 => {
                let id = self.input.u16()?;
                let parts = self.types.parts(id).ok_or(MessageProblem::NoItem(id))?;
                let tier = if parts.has(ItemParts::TIER) { self.input.u8()? } else { 0 };
                let count = self.input.u8()?;
                OnShrine::Thing { id, tier, places: (0..count).map(|_| self.input.imbued()).collect::<Result<_>>()? }
            }
            2 => {
                let has_room = self.input.flag()?;
                // ASSUMED(15.40): the official client does not show what the second one says.
                self.input.flag()?;
                OnShrine::Scroll { has_room }
            }
            value => return Err(MessageProblem::Value { what: "what lies on the shrine", value: value.into() }),
        };
        let count = self.input.u16()?;
        let offers = (0..count).map(|_| self.input.imbuement()).collect::<Result<_>>()?;
        let count = self.input.u32()?;
        let owned = (0..count).map(|_| Ok((self.input.u16()?, self.input.u16()?))).collect::<Result<_>>()?;
        Ok(Message::Shrine(Box::new(Shrine { lies, has_blank_scroll, offers, owned })))
    }

    pub(super) fn worn_imbuements(&mut self) -> Result<Message> {
        let count = self.input.u8()?;
        let worn = (0..count).map(|_| {
            let (slot, item) = (self.input.u8()?, self.item()?);
            let places = self.input.u8()?;
            Ok(WornImbuements { slot, item, places: (0..places).map(|_| self.input.lasting()).collect::<Result<_>>()? })
        });
        Ok(Message::WornImbuements(worn.collect::<Result<_>>()?))
    }
}
